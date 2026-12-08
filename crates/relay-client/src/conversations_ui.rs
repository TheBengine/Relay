/// How many other people a new group may start with: a Friends group holds 8
/// including its creator and needs two friends; a community group holds 10 and
/// needs one.
fn group_selection_range(bootstrap: &Bootstrap) -> std::ops::RangeInclusive<usize> {
    if friends_group_invites_offered(bootstrap) {
        // Friends are invited and join by accepting; one is enough to start.
        1..=relay_protocol::PEOPLE_GROUP_MAX_MEMBERS - 1
    } else if bootstrap.capabilities.iter().any(|c| c == "people-v1") {
        2..=relay_protocol::PEOPLE_GROUP_MAX_MEMBERS - 1
    } else {
        1..=9
    }
}

/// The Friends service adds people to a group only by invitation and acceptance.
fn friends_group_invites_offered(bootstrap: &Bootstrap) -> bool {
    friends_groups_offered(bootstrap)
        && bootstrap
            .capabilities
            .iter()
            .any(|c| c == relay_protocol::PEOPLE_GROUP_INVITES_CAPABILITY)
}

/// People already invited to this group by its owner and not yet answered.
fn waiting_invitees<'a>(bootstrap: &'a Bootstrap, channel: &str) -> Vec<&'a str> {
    bootstrap
        .group_invitations_sent
        .iter()
        .filter(|invitation| invitation.channel_id == channel)
        .map(|invitation| invitation.invitee_id.as_str())
        .collect()
}

/// Places left in a group of 8, counting invitations that have not been answered.
fn free_places(bootstrap: &Bootstrap, group: &ConversationInfo) -> usize {
    relay_protocol::PEOPLE_GROUP_MAX_MEMBERS.saturating_sub(
        group.member_ids.len() + waiting_invitees(bootstrap, &group.channel_id).len(),
    )
}

/// Friends the owner can still invite: not blocked, not inside, not already invited.
fn invite_candidates<'a>(bootstrap: &'a Bootstrap, group: &ConversationInfo) -> Vec<&'a User> {
    let waiting = waiting_invitees(bootstrap, &group.channel_id);
    bootstrap
        .members
        .iter()
        .filter(|member| {
            member.id != bootstrap.user.id
                && bootstrap.social.friends.contains(&member.id)
                && !bootstrap.social.blocked.contains(&member.id)
                && !group.member_ids.contains(&member.id)
                && !waiting.contains(&member.id.as_str())
        })
        .collect()
}

/// The Friends service offers groups of friends (an older one does not).
fn friends_groups_offered(bootstrap: &Bootstrap) -> bool {
    bootstrap.capabilities.iter().any(|c| c == "people-v1")
        && bootstrap
            .capabilities
            .iter()
            .any(|c| c == relay_protocol::PEOPLE_GROUPS_CAPABILITY)
}

/// A Friends group is the kind with no call room; a pair's call room is not shown as a group.
fn is_friends_group(bootstrap: &Bootstrap, group: &ConversationInfo) -> bool {
    group.kind == "group"
        && !bootstrap.conversations.iter().any(|room| {
            room.kind == "group_voice" && room.parent_id.as_ref() == Some(&group.channel_id)
        })
}

fn group_member_matches(member: &User, query: &str) -> bool {
    member.username.to_lowercase().contains(query)
        || profile_ui::display_name(member)
            .to_lowercase()
            .contains(query)
}

/// Reuse only a joinable room for this exact pair, never a larger private group.
fn private_friend_voice_room(bootstrap: &Bootstrap, peer: &str) -> Option<String> {
    if peer == bootstrap.user.id
        || !bootstrap.social.friends.iter().any(|id| id == peer)
        || bootstrap.social.blocked.iter().any(|id| id == peer)
        || !bootstrap.members.iter().any(|member| member.id == peer)
    {
        return None;
    }
    bootstrap
        .conversations
        .iter()
        .filter(|group| {
            group.kind == "group"
                && !group.archived
                && group.member_ids.len() == 2
                && group.member_ids.contains(&bootstrap.user.id)
                && group.member_ids.iter().any(|id| id == peer)
        })
        .flat_map(|group| {
            bootstrap.conversations.iter().filter(move |room| {
                room.kind == "group_voice"
                    && !room.archived
                    && room.parent_id.as_ref() == Some(&group.channel_id)
            })
        })
        .filter_map(|room| {
            bootstrap.channels.iter().find(|channel| {
                channel.id == room.channel_id && channel.kind == "voice" && channel.can_join
            })
        })
        .map(|channel| channel.id.clone())
        .min()
}

fn private_voice_room_name(peer: &User) -> String {
    let mut name = format!("Call with {}", profile_ui::display_name(peer));
    // The server bounds names in UTF-8 bytes, not characters.
    while name.len() > 64 {
        name.pop();
    }
    name
}

fn group_member_candidates<'a>(
    bootstrap: &'a Bootstrap,
    group: Option<&ConversationInfo>,
) -> Vec<&'a User> {
    bootstrap
        .members
        .iter()
        .filter(|member| {
            if let Some(group) = group {
                group.member_ids.contains(&member.id)
                    || (member.id != bootstrap.user.id
                        && bootstrap.social.friends.contains(&member.id)
                        && !bootstrap.social.blocked.contains(&member.id))
            } else {
                member.id != bootstrap.user.id
                    && bootstrap.social.friends.contains(&member.id)
                    && !bootstrap.social.blocked.contains(&member.id)
            }
        })
        .collect()
}

fn group_members_picker(
    ui: &mut egui::Ui,
    bootstrap: &Bootstrap,
    search: &mut String,
    selected: &mut Vec<String>,
    group: Option<&ConversationInfo>,
) {
    let limit = *group_selection_range(bootstrap).end() + usize::from(group.is_some());
    let people = bootstrap.capabilities.iter().any(|c| c == "people-v1");
    let candidates = group_member_candidates(bootstrap, group);
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let clear = ui
                .add_enabled(!search.is_empty(), secondary("Clear"))
                .clicked();
            if clear {
                search.clear();
            }
            let search_field = ui.add_sized(
                [ui.available_width(), 32.0],
                egui::TextEdit::singleline(search)
                    .id_source("group-member-search")
                    .hint_text(crate::app::hint("Search friends by name"))
                    .char_limit(100)
                    .desired_width(f32::INFINITY),
            );
            if clear {
                search_field.request_focus();
            }
        });
    });
    ui.label(if group.is_some() {
        format!(
            "{} of {limit} members · owner stays in the group",
            selected.len()
        )
    } else if friends_group_invites_offered(bootstrap) {
        format!("{} of {limit} friends to invite", selected.len())
    } else {
        format!("{} of {limit} friends selected", selected.len())
    });
    if friends_group_invites_offered(bootstrap) {
        ui.label(
            RichText::new("Each friend you pick gets an invitation and joins only if they accept. They do not need to know each other. Until they accept, they see only who invited them and the group's name.")
                .size(font_size(TEXT_CAPTION))
                .color(c_muted()),
        );
    } else if people {
        ui.label(
            RichText::new("Everyone in a group has to be friends with everyone else in it. Friends who do not know each other cannot be put in the same group.")
                .size(font_size(TEXT_CAPTION))
                .color(c_muted()),
        );
    }
    let query = search.trim().to_lowercase();
    let list_height = (ui.ctx().screen_rect().height() - 380.0).clamp(56.0, 240.0);
    egui::ScrollArea::vertical()
        .id_source("group-member-list")
        .max_height(list_height)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            let mut matches = 0;
            for member in candidates
                .iter()
                .filter(|member| group_member_matches(member, &query))
            {
                matches += 1;
                ui.push_id(&member.id, |ui| {
                    let mut checked = selected.contains(&member.id);
                    let protected = group.is_some_and(|group| member.id == group.owner_id);
                    let enabled = !protected && (checked || selected.len() < limit);
                    let name = profile_ui::display_name(member);
                    let label = if name == member.username {
                        name.to_owned()
                    } else {
                        format!("{name} (@{})", member.username)
                    };
                    let text = crate::settings_ui::single_line(
                        ui,
                        &label,
                        12.0,
                        if enabled { c_text() } else { c_muted() },
                        ui.available_width() - ui.spacing().icon_width - ui.spacing().icon_spacing,
                    );
                    let response = ui
                        .add_enabled(enabled, egui::Checkbox::new(&mut checked, text))
                        .on_hover_text(&label)
                        .on_disabled_hover_text(if protected {
                            "The owner stays in the group."
                        } else {
                            "Remove a selected friend before adding someone else."
                        });
                    // egui 0.27 omits disabled checkbox state from its accessibility node.
                    ui.ctx().accesskit_node_builder(response.id, |builder| {
                        if response.enabled() {
                            builder.clear_disabled();
                        } else {
                            builder.set_disabled();
                        }
                    });
                    if response.changed() {
                        selected.retain(|id| id != &member.id);
                        if checked {
                            selected.push(member.id.clone());
                        }
                    }
                });
            }
            if matches == 0 {
                ui.label(if candidates.is_empty() {
                    "Add friends before creating a group."
                } else {
                    "No friends match this search."
                });
            }
        });
}

#[cfg(test)]
mod group_picker_tests {
    use super::*;

    fn bootstrap() -> Bootstrap {
        let members: Vec<_> = (0..=13)
            .map(|index| User {
                id: format!("id{index}"),
                username: format!("friend{index}"),
                ..Default::default()
            })
            .collect();
        Bootstrap {
            user: members[0].clone(),
            members,
            social: SocialState {
                friends: (1..=12).map(|index| format!("id{index}")).collect(),
                blocked: vec!["id12".into()],
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn friends_groups_use_their_own_limits_and_only_when_the_service_offers_them() {
        let community = bootstrap();
        assert_eq!(group_selection_range(&community), 1..=9);
        let mut friends = bootstrap();
        friends.capabilities.push("people-v1".into());
        assert_eq!(group_selection_range(&friends), 2..=7);
        // An older Friends service has no groups, and a community never offers them.
        assert!(!friends_groups_offered(&friends));
        friends
            .capabilities
            .push(relay_protocol::PEOPLE_GROUPS_CAPABILITY.into());
        assert!(friends_groups_offered(&friends));
        let mut other = bootstrap();
        other
            .capabilities
            .push(relay_protocol::PEOPLE_GROUPS_CAPABILITY.into());
        assert!(!friends_groups_offered(&other));
    }

    #[test]
    fn a_pairs_call_room_is_not_listed_as_a_friends_group() {
        let conversation =
            |id: &str, kind: &str, parent: Option<&str>, members: &[&str]| ConversationInfo {
                channel_id: id.into(),
                kind: kind.into(),
                owner_id: "me".into(),
                parent_id: parent.map(str::to_owned),
                archived: false,
                member_ids: members.iter().map(|m| m.to_string()).collect(),
            };
        let mut b = bootstrap();
        b.conversations = vec![
            conversation("pair", "group", None, &["me", "a"]),
            conversation("pair-call", "group_voice", Some("pair"), &[]),
            conversation("trio", "group", None, &["me", "a", "b"]),
            conversation("two-left", "group", None, &["me", "a"]),
        ];
        let shown: Vec<_> = b
            .conversations
            .iter()
            .filter(|c| is_friends_group(&b, c))
            .map(|c| c.channel_id.as_str())
            .collect();
        assert_eq!(shown, ["trio", "two-left"]);
    }

    fn invited(world: &mut Bootstrap) {
        world.capabilities.push("people-v1".into());
        world
            .capabilities
            .push(relay_protocol::PEOPLE_GROUPS_CAPABILITY.into());
    }

    #[test]
    fn invitations_change_how_many_friends_a_new_group_needs_and_only_with_the_capability() {
        let mut friends = bootstrap();
        invited(&mut friends);
        assert_eq!(group_selection_range(&friends), 2..=7);
        assert!(!friends_group_invites_offered(&friends));
        friends
            .capabilities
            .push(relay_protocol::PEOPLE_GROUP_INVITES_CAPABILITY.into());
        assert!(friends_group_invites_offered(&friends));
        assert_eq!(group_selection_range(&friends), 1..=7);
        // A community, even one that claims the name, is never the Friends service.
        let mut community = bootstrap();
        community
            .capabilities
            .push(relay_protocol::PEOPLE_GROUP_INVITES_CAPABILITY.into());
        assert!(!friends_group_invites_offered(&community));
        assert_eq!(group_selection_range(&community), 1..=9);
    }

    #[test]
    fn only_unblocked_friends_outside_the_group_and_not_already_invited_can_be_invited() {
        let mut world = bootstrap();
        invited(&mut world);
        let group = ConversationInfo {
            channel_id: "g".into(),
            kind: "group".into(),
            owner_id: "id0".into(),
            member_ids: vec!["id0".into(), "id1".into()],
            ..Default::default()
        };
        world.group_invitations_sent = vec![
            relay_protocol::SentGroupInvitation {
                channel_id: "g".into(),
                invitee_id: "id2".into(),
            },
            relay_protocol::SentGroupInvitation {
                channel_id: "another".into(),
                invitee_id: "id3".into(),
            },
        ];
        let ids: Vec<_> = invite_candidates(&world, &group)
            .iter()
            .map(|user| user.id.as_str())
            .collect();
        // id1 is inside, id2 is waiting here, id12 is blocked, id13 is not a friend.
        assert!(!ids.contains(&"id0") && !ids.contains(&"id1") && !ids.contains(&"id2"));
        assert!(!ids.contains(&"id12") && !ids.contains(&"id13"));
        assert!(
            ids.contains(&"id3"),
            "an invitation to another group does not count"
        );
        assert_eq!(ids.len(), 9);
        // Members and waiting invitations both hold a place out of eight.
        assert_eq!(free_places(&world, &group), 8 - 2 - 1);
        let mut full = group.clone();
        full.member_ids = (0..8).map(|n| format!("m{n}")).collect();
        assert_eq!(free_places(&world, &full), 0);
    }

    #[test]
    fn generated_private_room_name_fits_the_server_limit_with_unicode() {
        let mut peer = bootstrap().members[1].clone();
        peer.profile.display_name = "🎧朋友".repeat(16);
        let name = private_voice_room_name(&peer);
        assert!(name.starts_with("Call with ") && name.len() <= 64);
        assert!(name.contains('友'));
    }
    #[test]
    fn private_voice_selection_requires_the_exact_friend_pair_and_current_permission() {
        let mut b = bootstrap();
        b.channels = vec![Channel {
            id: "pair-voice".into(),
            kind: "voice".into(),
            can_join: true,
            ..Default::default()
        }];
        b.conversations = vec![
            ConversationInfo {
                channel_id: "pair".into(),
                kind: "group".into(),
                member_ids: vec!["id0".into(), "id1".into()],
                ..Default::default()
            },
            ConversationInfo {
                channel_id: "pair-voice".into(),
                kind: "group_voice".into(),
                parent_id: Some("pair".into()),
                ..Default::default()
            },
        ];
        assert_eq!(
            private_friend_voice_room(&b, "id1").as_deref(),
            Some("pair-voice")
        );
        b.conversations[0].member_ids.push("id2".into());
        assert!(
            private_friend_voice_room(&b, "id1").is_none(),
            "a larger group is never a one-to-one room"
        );
        b.conversations[0].member_ids.pop();
        b.channels[0].can_join = false;
        assert!(private_friend_voice_room(&b, "id1").is_none());
        b.channels[0].can_join = true;
        b.social.blocked.push("id1".into());
        assert!(private_friend_voice_room(&b, "id1").is_none());
        b.social.blocked.retain(|id| id != "id1");
        b.social.friends.retain(|id| id != "id1");
        b.social.incoming.push("id1".into());
        assert!(
            private_friend_voice_room(&b, "id1").is_none(),
            "a pending request grants no private voice action"
        );
        b.social.friends.push("id1".into());
        b.conversations[0].archived = true;
        assert!(private_friend_voice_room(&b, "id1").is_none());
        assert!(private_friend_voice_room(&b, "id0").is_none());
    }
    #[test]
    fn member_search_preserves_existing_members_and_excludes_blocked_new_recipients() {
        let mut bootstrap = bootstrap();
        bootstrap.members[1].profile.display_name = "Friday Captain".into();
        assert!(group_member_matches(&bootstrap.members[1], "captain"));
        assert!(group_member_matches(&bootstrap.members[1], "friend1"));
        let ids: Vec<_> = group_member_candidates(&bootstrap, None)
            .iter()
            .map(|member| member.id.as_str())
            .collect();
        assert_eq!(ids.len(), 11);
        assert!(!ids.contains(&"id0"));
        assert!(!ids.contains(&"id12"));
        assert!(!ids.contains(&"id13"));
        let group = ConversationInfo {
            owner_id: "id0".into(),
            member_ids: vec!["id0".into(), "id12".into(), "id13".into()],
            ..Default::default()
        };
        let ids: Vec<_> = group_member_candidates(&bootstrap, Some(&group))
            .iter()
            .map(|member| member.id.as_str())
            .collect();
        assert!(ids.contains(&"id0"));
        assert!(ids.contains(&"id12"));
        assert!(ids.contains(&"id13"));
    }

    fn frame(
        ctx: &egui::Context,
        bootstrap: &Bootstrap,
        search: &mut String,
        selected: &mut Vec<String>,
        group: Option<&ConversationInfo>,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(940.0, 650.0))),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.set_max_width(420.0);
                    group_members_picker(ui, bootstrap, search, selected, group);
                });
            },
        )
    }

    fn click_checkbox(output: egui::FullOutput, name: &str, enabled: bool) -> Vec<egui::Event> {
        let update = output.platform_output.accesskit_update.unwrap();
        let (_, node) = update
            .nodes
            .iter()
            .find(|(_, node)| {
                node.role() == egui::accesskit::Role::CheckBox && node.name() == Some(name)
            })
            .unwrap();
        assert_eq!(!node.is_disabled(), enabled);
        let bounds = node.bounds().unwrap();
        let pos = Pos2::new(
            ((bounds.x0 + bounds.x1) * 0.5) as f32,
            ((bounds.y0 + bounds.y1) * 0.5) as f32,
        );
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::default(),
            },
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::default(),
            },
        ]
    }

    #[test]
    fn clearing_a_focused_recipient_query_keeps_selection_and_accessibility_focus_valid() {
        let bootstrap = bootstrap();
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut search = "friend1".to_owned();
        let mut selected = vec!["id1".to_owned()];
        frame(&ctx, &bootstrap, &mut search, &mut selected, None, vec![]);
        let output = frame(&ctx, &bootstrap, &mut search, &mut selected, None, vec![]);
        let update = output.platform_output.accesskit_update.unwrap();
        let clear_id = update
            .nodes
            .iter()
            .find(|(_, node)| {
                node.role() == egui::accesskit::Role::Button && node.name() == Some("Clear")
            })
            .unwrap()
            .0;
        let output = frame(
            &ctx,
            &bootstrap,
            &mut search,
            &mut selected,
            None,
            vec![egui::Event::AccessKitActionRequest(
                egui::accesskit::ActionRequest {
                    action: egui::accesskit::Action::Default,
                    target: clear_id,
                    data: None,
                },
            )],
        );
        assert!(search.is_empty());
        assert_eq!(selected, ["id1"]);
        let update = output.platform_output.accesskit_update.unwrap();
        assert!(update.nodes.iter().any(|(id, _)| *id == update.focus));
        for _ in 0..3 {
            let output = frame(&ctx, &bootstrap, &mut search, &mut selected, None, vec![]);
            let update = output.platform_output.accesskit_update.unwrap();
            assert!(update.nodes.iter().any(|(id, _)| *id == update.focus));
        }
    }

    #[test]
    fn filtered_checkbox_input_enforces_limit_and_keeps_hidden_selections() {
        let bootstrap = bootstrap();
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut search = "  FRIEND10  ".to_owned();
        let mut selected: Vec<_> = (1..=9).map(|index| format!("id{index}")).collect();
        frame(&ctx, &bootstrap, &mut search, &mut selected, None, vec![]);
        let output = frame(&ctx, &bootstrap, &mut search, &mut selected, None, vec![]);
        let events = click_checkbox(output, "friend10", false);
        frame(&ctx, &bootstrap, &mut search, &mut selected, None, events);
        assert_eq!(selected.len(), 9);
        assert!(!selected.contains(&"id10".into()));
        search = "friend1".into();
        frame(&ctx, &bootstrap, &mut search, &mut selected, None, vec![]);
        let output = frame(&ctx, &bootstrap, &mut search, &mut selected, None, vec![]);
        let events = click_checkbox(output, "friend1", true);
        frame(&ctx, &bootstrap, &mut search, &mut selected, None, events);
        assert_eq!(selected.len(), 8);
        assert!(!selected.contains(&"id1".into()));
        search = "friend10".into();
        frame(&ctx, &bootstrap, &mut search, &mut selected, None, vec![]);
        let output = frame(&ctx, &bootstrap, &mut search, &mut selected, None, vec![]);
        let events = click_checkbox(output, "friend10", true);
        frame(&ctx, &bootstrap, &mut search, &mut selected, None, events);
        assert_eq!(selected.len(), 9);
        assert!(selected.contains(&"id10".into()));
        assert!((2..=9).all(|index| selected.contains(&format!("id{index}"))));
    }

    #[test]
    fn editing_cannot_remove_the_owner_or_add_an_eleventh_member() {
        let bootstrap = bootstrap();
        let group = ConversationInfo {
            owner_id: "id0".into(),
            member_ids: (0..=9).map(|index| format!("id{index}")).collect(),
            ..Default::default()
        };
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut selected = group.member_ids.clone();
        let mut search = "friend0".to_owned();
        frame(
            &ctx,
            &bootstrap,
            &mut search,
            &mut selected,
            Some(&group),
            vec![],
        );
        let output = frame(
            &ctx,
            &bootstrap,
            &mut search,
            &mut selected,
            Some(&group),
            vec![],
        );
        let events = click_checkbox(output, "friend0", false);
        frame(
            &ctx,
            &bootstrap,
            &mut search,
            &mut selected,
            Some(&group),
            events,
        );
        assert_eq!(selected, group.member_ids);
        search = "friend10".into();
        let output = frame(
            &ctx,
            &bootstrap,
            &mut search,
            &mut selected,
            Some(&group),
            vec![],
        );
        let events = click_checkbox(output, "friend10", false);
        frame(
            &ctx,
            &bootstrap,
            &mut search,
            &mut selected,
            Some(&group),
            events,
        );
        assert_eq!(selected, group.member_ids);
    }

    #[test]
    fn group_search_clear_button_stays_inside_dialog_at_large_text() {
        for (width, height, font_scale) in [
            (1320.0, 850.0, 1.0),
            (940.0, 650.0, 1.0),
            (940.0 / 1.4, 650.0 / 1.4, 1.4),
        ] {
            let mut bootstrap = bootstrap();
            for member in &mut bootstrap.members {
                member.profile.display_name = "W".repeat(32);
            }
            let ctx = egui::Context::default();
            configure(&ctx);
            ctx.enable_accesskit();
            let mut style = (*ctx.style()).clone();
            for font in style.text_styles.values_mut() {
                font.size *= font_scale;
            }
            ctx.set_style(style);
            let mut search = "friend".to_owned();
            let mut selected = vec![];
            let mut name = "Friday group".to_owned();
            let mut previous_width = None;
            for index in 0..12 {
                let mut body_right = 0.0;
                let output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            Pos2::ZERO,
                            Vec2::new(width, height),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        desktop_ui::dialog(ctx, "Create Conversation")
                            .id(egui::Id::new("group-layout"))
                            .default_width(420.0)
                            .show(ctx, |ui| {
                                body_right = ui.available_rect_before_wrap().right();
                                ui.label("New Group DM");
                                ui.add(
                                    egui::TextEdit::singleline(&mut name)
                                        .desired_width(f32::INFINITY),
                                );
                                group_members_picker(
                                    ui,
                                    &bootstrap,
                                    &mut search,
                                    &mut selected,
                                    None,
                                );
                                ui.label(
                                    "Each conversation uses its own end-to-end encrypted group.",
                                );
                                ui.horizontal(|ui| {
                                    ui.add(secondary("Cancel"));
                                    ui.add(primary("Create"));
                                });
                            });
                    },
                );
                let update = output.platform_output.accesskit_update.unwrap();
                let clear = update
                    .nodes
                    .iter()
                    .find(|(_, node)| {
                        node.role() == egui::accesskit::Role::Button && node.name() == Some("Clear")
                    })
                    .unwrap()
                    .1
                    .bounds()
                    .unwrap();
                assert!(
                    clear.x1 <= f64::from(body_right) + 0.5,
                    "Clear {clear:?} exceeds body right{body_right} at font{font_scale}"
                );
                for (_, node) in update
                    .nodes
                    .iter()
                    .filter(|(_, node)| node.role() == egui::accesskit::Role::CheckBox)
                {
                    assert!(
                        node.bounds().unwrap().x1 <= f64::from(body_right) + 0.5,
                        "A long recipient row exceeds the dialog body."
                    );
                }
                let window =
                    ctx.memory(|memory| memory.area_rect(egui::Id::new("group-layout")).unwrap());
                if index > 8 {
                    assert!(
                        (window.width() - previous_width.unwrap_or(window.width())).abs() < 0.5,
                        "Dialog keeps growing: {window:?}"
                    );
                }
                previous_width = Some(window.width());
            }
        }
    }
}

impl RelayApp {
    /// The Friends service adds people to groups by invitation only.
    pub(super) fn people_group_invites(&self) -> bool {
        self.bootstrap
            .as_ref()
            .is_some_and(|b| friends_group_invites_offered(b))
    }

    /// Members, waiting invitations and a way to invite more, for a Friends group.
    /// Only the owner changes anything; everyone else just sees who is in it.
    fn friends_group_panel(&mut self, ui: &mut egui::Ui, b: &Bootstrap, info: &ConversationInfo) {
        let is_owner = info.owner_id == b.user.id;
        let name_of = |id: &str| {
            b.members
                .iter()
                .find(|member| member.id == id)
                .map(|member| profile_ui::display_name(member).to_owned())
                .unwrap_or_else(|| "A member".into())
        };
        ui.label(RichText::new("Members").strong());
        let mut remove: Option<String> = None;
        for id in &info.member_ids {
            ui.horizontal(|ui| {
                ui.label(format!(
                    "{}{}",
                    name_of(id),
                    if *id == info.owner_id {
                        " · owner"
                    } else if *id == b.user.id {
                        " · you"
                    } else {
                        ""
                    }
                ));
                if is_owner && *id != b.user.id && ui.small_button("Remove").clicked() {
                    remove = Some(id.clone());
                }
            });
        }
        if let Some(removed) = remove {
            let remaining: Vec<_> = info
                .member_ids
                .iter()
                .filter(|id| **id != removed)
                .cloned()
                .collect();
            self.admin_request(
                AdminMethod::Patch,
                format!("/api/conversations/{}", info.channel_id),
                json!({ "member_ids": remaining }),
                "action:conversation:edit".into(),
            );
        }
        if !is_owner {
            ui.label(
                RichText::new("Only the group's owner can invite or remove people.")
                    .size(font_size(TEXT_CAPTION))
                    .color(c_muted()),
            );
            return;
        }
        let waiting: Vec<String> = waiting_invitees(b, &info.channel_id)
            .into_iter()
            .map(str::to_owned)
            .collect();
        if !waiting.is_empty() {
            ui.add_space(6.0);
            ui.label(RichText::new("Waiting for an answer").strong());
            ui.label(
                RichText::new("They are not in the group, and see only your name and the group's name, until they accept.")
                    .size(font_size(TEXT_CAPTION))
                    .color(c_muted()),
            );
        }
        let mut revoke: Option<String> = None;
        for id in &waiting {
            ui.horizontal(|ui| {
                ui.label(name_of(id));
                if ui.small_button("Revoke").clicked() {
                    revoke = Some(id.clone());
                }
            });
        }
        if let Some(id) = revoke {
            self.admin_request(
                AdminMethod::Delete,
                format!("/api/conversations/{}/invitations/{id}", info.channel_id),
                Value::Null,
                "action:group-invite".into(),
            );
        }
        let free = free_places(b, info);
        ui.add_space(6.0);
        ui.label(RichText::new("Invite friends").strong());
        if free == 0 {
            ui.label(
                RichText::new(
                    "The group is full: 8 people, counting invitations that are waiting.",
                )
                .size(font_size(TEXT_CAPTION))
                .color(c_muted()),
            );
            return;
        }
        let candidates = invite_candidates(b, info);
        if candidates.is_empty() {
            ui.label(
                RichText::new("None of your friends can be invited right now.")
                    .size(font_size(TEXT_CAPTION))
                    .color(c_muted()),
            );
            return;
        }
        for friend in candidates {
            let mut chosen = self.admin_ui.conversation_members.contains(&friend.id);
            let enabled = chosen || self.admin_ui.conversation_members.len() < free;
            if ui
                .add_enabled(
                    enabled,
                    egui::Checkbox::new(&mut chosen, profile_ui::display_name(friend)),
                )
                .changed()
            {
                self.admin_ui
                    .conversation_members
                    .retain(|id| *id != friend.id);
                if chosen {
                    self.admin_ui.conversation_members.push(friend.id.clone());
                }
            }
        }
        ui.label(
            RichText::new(format!(
                "{} place{} left. Each friend joins only if they accept.",
                free,
                if free == 1 { "" } else { "s" }
            ))
            .size(font_size(TEXT_CAPTION))
            .color(c_muted()),
        );
        if ui
            .add_enabled(
                !self.admin_ui.conversation_members.is_empty(),
                primary("Send invitations"),
            )
            .clicked()
        {
            for id in std::mem::take(&mut self.admin_ui.conversation_members) {
                self.admin_request(
                    AdminMethod::Post,
                    format!("/api/conversations/{}/invitations", info.channel_id),
                    json!({ "user_id": id }),
                    "action:group-invite".into(),
                );
            }
        }
    }

    /// Invitations to groups, in the Friends area: who invited you and the
    /// group's name, and a plain statement of what accepting does and does not do.
    pub(super) fn group_invitations_ui(&mut self, ui: &mut egui::Ui, b: &Bootstrap) {
        if !friends_group_invites_offered(b) || b.group_invitations.is_empty() {
            return;
        }
        ui.label(RichText::new("Group invitations").strong());
        let mut answer: Option<(String, &'static str)> = None;
        for invitation in &b.group_invitations {
            let who = b
                .members
                .iter()
                .find(|member| member.id == invitation.inviter_id)
                .map(|member| profile_ui::display_name(member).to_owned())
                .unwrap_or_else(|| "A friend".into());
            ui.group(|ui| {
                ui.label(format!("{who} invited you to “{}”", invitation.name));
                ui.label(
                    RichText::new("You will not see who else is in it, or any of its messages, until you accept. Accepting makes you a member of this group only: it does not make you friends with its members.")
                        .size(font_size(TEXT_CAPTION))
                        .color(c_muted()),
                );
                ui.horizontal(|ui| {
                    if ui.add(primary("Accept")).clicked() {
                        answer = Some((invitation.channel_id.clone(), "accept"));
                    }
                    if ui.add(secondary("Decline")).clicked() {
                        answer = Some((invitation.channel_id.clone(), "decline"));
                    }
                });
            });
        }
        if let Some((channel, action)) = answer {
            self.admin_request(
                AdminMethod::Post,
                format!("/api/group-invitations/{channel}/{action}"),
                Value::Null,
                "action:group-invite".into(),
            );
        }
        ui.separator();
    }

    pub(super) fn people_groups(&self) -> bool {
        self.bootstrap.as_ref().is_some_and(|b| friends_groups_offered(b))
    }
    /// This channel is a group of friends on the Friends service shown right now.
    pub(super) fn friends_group_channel(&self, url: &str, channel: &str) -> bool {
        url == self.login.url
            && self.bootstrap.as_ref().is_some_and(|b| {
                friends_groups_offered(b)
                    && b.conversations
                        .iter()
                        .any(|c| c.channel_id == channel && is_friends_group(b, c))
            })
    }
    pub(super) fn conversation_info(&self, channel: &str) -> Option<&ConversationInfo> {
        self.bootstrap
            .as_ref()?
            .conversations
            .iter()
            .find(|c| c.channel_id == channel)
    }
    pub(super) fn community_channel(&self, channel: &Channel) -> bool {
        channel.voice_parent_id.is_none()
            && self
                .conversation_info(&channel.id)
                .is_none_or(|c| !matches!(c.kind.as_str(), "group" | "group_voice" | "thread"))
    }
    pub(super) fn open_conversation_create(&mut self, kind: &str, parent: Option<String>) {
        self.admin_ui.conversation_create = true;
        self.admin_ui.conversation_kind = kind.into();
        self.admin_ui.conversation_name.clear();
        self.admin_ui.conversation_members.clear();
        self.admin_ui.conversation_member_search.clear();
        self.admin_ui.conversation_parent = parent;
    }
    pub(super) fn open_friend_voice_room(&mut self, peer: &str) {
        let Some(bootstrap) = self.bootstrap.clone() else {
            return;
        };
        if !bootstrap
            .capabilities
            .iter()
            .any(|cap| cap == "conversations-v1")
        {
            self.notice = Some((
                "Update this server to open private voice rooms.".into(),
                Instant::now(),
            ));
            return;
        }
        if bootstrap.social.blocked.iter().any(|id| id == peer)
            || !bootstrap.social.friends.iter().any(|id| id == peer)
        {
            self.notice = Some((
                "Accept the friend request before opening a private voice room.".into(),
                Instant::now(),
            ));
            return;
        }
        let Some(member) = bootstrap
            .members
            .iter()
            .find(|member| member.id == peer && member.id != bootstrap.user.id)
        else {
            return;
        };
        self.profile_ui.card = None;
        if let Some(room) = private_friend_voice_room(&bootstrap, peer) {
            // Opening a room never starts physical capture or leaves another call.
            self.select(Target::Channel(room));
        } else {
            let name = private_voice_room_name(member);
            self.open_conversation_create("group", None);
            self.admin_ui.conversation_name = name;
            self.admin_ui.conversation_members = vec![peer.into()];
        }
    }
    pub(super) fn conversation_dialogs(&mut self, ctx: &egui::Context) {
        let Some(b) = self.bootstrap.clone() else {
            return;
        };
        if self.admin_ui.conversation_create {
            let mut open = true;
            let mut create = false;
            let mut cancel = false;
            // One title that names what is being made; it used to read
            // "Create Conversation" over a second, different sub-title.
            let title = match self.admin_ui.conversation_kind.as_str() {
                "group" => "New group",
                "thread" => "New thread or post",
                "forum" => "New forum channel",
                "announcement" => "New announcement channel",
                "stage" => "New stage channel",
                _ => "New conversation",
            };
            let window = desktop_ui::dialog(ctx, title)
                .id(egui::Id::new("create-conversation"))
                .open(&mut open)
                .default_width(440.0)
                .collapsible(false);
            let valid = !self.admin_ui.conversation_name.trim().is_empty()
                && (self.admin_ui.conversation_kind != "group"
                    || group_selection_range(&b)
                        .contains(&self.admin_ui.conversation_members.len()));
            let pending = self
                .admin_requests
                .values()
                .any(|v| v == "action:conversation:create");
            let confirm_label = if friends_group_invites_offered(&b) {
                "Send invitations"
            } else if self.admin_ui.conversation_kind == "group" {
                "Create group"
            } else {
                "Create"
            };
            if host_setup_ui::show_with_header_and_footer(ctx, window, title, |ui| {
                field_label(
                    ui,
                    if self.admin_ui.conversation_kind == "group" { "GROUP NAME" } else { "NAME" },
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.admin_ui.conversation_name)
                        .char_limit(64)
                        .hint_text(crate::app::hint(if self.admin_ui.conversation_kind == "group" {
                            "Game night, Study group…"
                        } else {
                            "Name"
                        }))
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(crate::appearance::SPACE_3);
                if self.admin_ui.conversation_kind == "group" {
                    group_members_picker(
                        ui,
                        &b,
                        &mut self.admin_ui.conversation_member_search,
                        &mut self.admin_ui.conversation_members,
                        None,
                    );
                }
                ui.label(RichText::new(if b.protection.level == relay_protocol::ProtectionLevel::Open {
                    "End-to-end encryption is off for this server. Members accept its choice before joining calls."
                } else {
                    if self.in_people() {
                        "Messages in this group are end-to-end encrypted, so the Friends service cannot read them. Group calls are not offered here."
                    } else {
                        "Messages and calls use this conversation's own end-to-end encrypted group."
                    }
                }).color(c_muted()));
            }, |ui| {
                create = ui
                    .add_enabled(valid && !pending, primary(confirm_label))
                    .clicked();
                cancel = ui.add_enabled(!pending, secondary("Cancel")).clicked();
            }) {
                open = false;
                // Closing never creates the conversation.
                create = false;
            }
            self.admin_ui.conversation_create = open && !cancel;
            if create {
                self.admin_request(AdminMethod::Post,"/api/conversations".into(),json!({"name":self.admin_ui.conversation_name,"kind":self.admin_ui.conversation_kind,"parent_id":self.admin_ui.conversation_parent,"member_ids":self.admin_ui.conversation_members}),"action:conversation:create".into());
            }
        }
        if let Some(channel) = self.admin_ui.conversation_edit.clone() {
            let Some(info) = b
                .conversations
                .iter()
                .find(|c| c.channel_id == channel)
                .cloned()
            else {
                self.admin_ui.conversation_edit = None;
                return;
            };
            let mut open = true;
            let title = settings_title(&info.kind);
            let window = desktop_ui::dialog(ctx, title)
                .id(egui::Id::new("conversation-settings"))
                .open(&mut open)
                .default_width(440.0)
                .collapsible(false);
            let leave_confirm = egui::Id::new(("leave-group-confirm", &channel));
            // The shared header (title, Close, Escape) stays above the scrolling body.
            if host_setup_ui::show_with_header(ctx, window, title, |ui| {
                let can_edit = info.owner_id == b.user.id
                    || (info.kind != "group" && b.has_permission(PERMISSION_CHANNELS));
                ui.add_enabled_ui(can_edit, |ui| {
                    field_label(ui, if info.kind == "group" { "GROUP NAME" } else { "NAME" });
                    ui.add(
                        egui::TextEdit::singleline(&mut self.admin_ui.conversation_edit_name)
                            .char_limit(64)
                            .desired_width(f32::INFINITY),
                    );
                    if info.kind == "group" {
                        if friends_group_invites_offered(&b) {
                            self.friends_group_panel(ui, &b, &info);
                        } else {
                            group_members_picker(
                                ui,
                                &b,
                                &mut self.admin_ui.conversation_member_search,
                                &mut self.admin_ui.conversation_edit_members,
                                Some(&info),
                            );
                        }
                    }
                    if info.kind == "thread"
                        && ui
                            .button(if info.archived {
                                "Unarchive Thread"
                            } else {
                                "Archive Thread"
                            })
                            .clicked()
                    {
                        self.admin_request(
                            AdminMethod::Patch,
                            format!("/api/conversations/{channel}"),
                            json!({"archived":!info.archived}),
                            "action:conversation:edit".into(),
                        );
                    }
                    let valid = !self.admin_ui.conversation_edit_name.trim().is_empty()
                        && (info.kind != "group"
                            || friends_group_invites_offered(&b)
                            || (2..=*group_selection_range(&b).end() + 1)
                                .contains(&self.admin_ui.conversation_edit_members.len()));
                    ui.add_space(crate::appearance::SPACE_4);
                    button_row(ui, |ui| {
                        if ui.add_enabled(valid, primary("Save changes")).clicked() {
                            let mut body = json!({"name":self.admin_ui.conversation_edit_name});
                            if info.kind == "group" && !friends_group_invites_offered(&b) {
                                body["member_ids"] = json!(self.admin_ui.conversation_edit_members);
                            }
                            self.admin_request(
                                AdminMethod::Patch,
                                format!("/api/conversations/{channel}"),
                                body,
                                "action:conversation:edit".into(),
                            );
                        }
                        if ui.add(secondary("Reset")).clicked() {
                            self.admin_ui.conversation_edit_name = b
                                .channels
                                .iter()
                                .find(|c| c.id == channel)
                                .map(|c| c.name.clone())
                                .unwrap_or_default();
                            self.admin_ui.conversation_edit_members = info.member_ids.clone();
                        }
                    });
                });
                // Leaving is set apart at the bottom, in red, and asks first.
                if info.kind == "group" {
                    ui.add_space(crate::appearance::SPACE_4);
                    ui.separator();
                    let confirming = ui.data(|d| d.get_temp::<bool>(leave_confirm).unwrap_or(false));
                    if !confirming {
                        if ui
                            .add(egui::Button::new(RichText::new("Leave group…").color(c_bad())).frame(false))
                            .clicked()
                        {
                            ui.data_mut(|d| d.insert_temp(leave_confirm, true));
                        }
                    } else {
                        ui.label(RichText::new(format!("Leave {}?", self.admin_ui.conversation_edit_name.trim())).strong());
                        ui.label(RichText::new("You won't see new messages unless someone adds you again.").color(c_muted()));
                        ui.add_space(crate::appearance::SPACE_2);
                        button_row(ui, |ui| {
                            if ui.add(danger("Leave group")).clicked() {
                                ui.data_mut(|d| d.remove::<bool>(leave_confirm));
                                self.admin_request(
                                    AdminMethod::Delete,
                                    format!("/api/conversations/{channel}"),
                                    Value::Null,
                                    "action:conversation:edit".into(),
                                );
                            }
                            if ui.add(secondary("Cancel")).clicked() {
                                ui.data_mut(|d| d.remove::<bool>(leave_confirm));
                            }
                        });
                    }
                }
            }) {
                open = false;
            }
            if !open {
                ctx.data_mut(|d| d.remove::<bool>(leave_confirm));
                self.admin_ui.conversation_edit = None;
            }
        }
    }
    pub(super) fn open_conversation_settings(&mut self, channel: &str) {
        let Some(b) = self.bootstrap.as_ref() else {
            return;
        };
        let Some(info) = b.conversations.iter().find(|c| c.channel_id == channel) else {
            return;
        };
        self.admin_ui.conversation_member_search.clear();
        self.admin_ui.conversation_members.clear();
        self.admin_ui.conversation_edit = Some(channel.into());
        self.admin_ui.conversation_edit_name = b
            .channels
            .iter()
            .find(|c| c.id == channel)
            .map(|c| c.name.clone())
            .unwrap_or_default();
        self.admin_ui.conversation_edit_members = info.member_ids.clone();
    }
    pub(super) fn conversation_toolbar(&mut self, ui: &mut egui::Ui) {
        let Some(Target::Channel(channel)) = self.current.clone() else {
            return;
        };
        let Some(b) = self.bootstrap.clone() else {
            return;
        };
        let info = self.conversation_info(&channel).cloned();
        if info.as_ref().is_none_or(|info| !matches!(info.kind.as_str(), "group" | "thread")) {
            return;
        }
        // The same 16-point inset as the header and the messages; it used to
        // sit flush against the sidebar.
        egui::Frame::none()
            .inner_margin(Margin::symmetric(crate::appearance::SPACE_4, crate::appearance::SPACE_2))
            .show(ui, |ui| ui.horizontal_wrapped(|ui| {
            if let Some(info) = &info {
                if info.kind == "group" {
                    let waiting = if friends_group_invites_offered(&b) && info.owner_id == b.user.id
                    {
                        waiting_invitees(&b, &channel).len()
                    } else {
                        0
                    };
                    ui.label(if waiting > 0 {
                        format!(
                            "{} members · {waiting} invitation{} waiting for an answer",
                            info.member_ids.len(),
                            if waiting == 1 { "" } else { "s" }
                        )
                    } else {
                        format!("{} members", info.member_ids.len())
                    });
                    if let Some(call) = b.conversations.iter().find(|c| {
                        c.kind == "group_voice" && c.parent_id.as_deref() == Some(&channel)
                    }) {
                        if ui.add(secondary("Join call")).clicked() {
                            self.select(Target::Channel(call.channel_id.clone()));
                            self.join_voice(call.channel_id.clone());
                        }
                    }
                }
                if matches!(info.kind.as_str(), "group" | "thread")
                    && ui.add(secondary(settings_title(&info.kind))).clicked()
                {
                    self.open_conversation_settings(&channel);
                }
                if info.kind == "thread" {
                    if info.archived {
                        ui.label("Archived · Read Only");
                    }
                    if let Some(parent) = &info.parent_id {
                        // Says where "back" goes: the parent channel by name.
                        let parent_name = b
                            .channels
                            .iter()
                            .find(|c| c.id == *parent)
                            .map(|c| format!("← #{}", c.name))
                            .unwrap_or_else(|| "← Back to channel".into());
                        if ui.add(secondary(&parent_name)).clicked() {
                            self.select(Target::Channel(parent.clone()));
                        }
                    }
                }
            }
        }));
    }
    pub(super) fn threads_navigation(&mut self, ui: &mut egui::Ui) {
        let Some(b) = self.bootstrap.clone() else {
            return;
        };
        let threads: Vec<_> = b
            .conversations
            .iter()
            .filter(|c| c.kind == "thread")
            .collect();
        if threads.is_empty() {
            return;
        }
        ui.collapsing("Threads & Forum Posts", |ui| {
            for thread in threads {
                if let Some(channel) = b.channels.iter().find(|c| c.id == thread.channel_id) {
                    if ui
                        .selectable_label(
                            self.current == Some(Target::Channel(channel.id.clone())),
                            format!(
                                "{}{}{}",
                                if self.conversation_has_draft(&Target::Channel(channel.id.clone())) {
                                    "Draft · "
                                } else {
                                    ""
                                },
                                channel.name,
                                if thread.archived { " · Archived" } else { "" }
                            ),
                        )
                        .clicked()
                    {
                        self.select(Target::Channel(channel.id.clone()));
                    }
                }
            }
        });
    }
    pub(super) fn groups_navigation(&mut self, ui: &mut egui::Ui) {
        let Some(b) = self.bootstrap.clone() else {
            return;
        };
        for (label, page, shape) in [
            ("Friends", SettingsTab::Friends, Icon::Users),
            ("Inbox", SettingsTab::Mentions, Icon::Inbox),
        ] {
            if icon_nav_row(
                ui,
                ("home-nav", page as u8),
                shape,
                label,
                self.home_page == Some(page),
            )
            .clicked()
            {
                self.home_page = Some(page);
            }
        }
        ui.add_space(12.0);
        // The same header as a server's channel categories.
        ui.horizontal(|ui| {
            ui.add_space(14.0);
            ui.label(
                RichText::new("DIRECT MESSAGES")
                    .size(font_size(TEXT_CAPTION))
                    .family(egui::FontFamily::Name("Relay Semibold".into()))
                    .strong()
                    .color(c_muted()),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if (!self.in_people() || self.people_groups())
                    && icon_button(
                        ui,
                        Icon::Plus,
                        false,
                        if self.in_people() {
                            "New group of friends"
                        } else {
                            "New group message"
                        },
                    )
                    .clicked()
                {
                    self.open_conversation_create("group", None);
                }
            });
        });
        if friends_group_invites_offered(&b) && !b.group_invitations.is_empty() {
            let count = b.group_invitations.len();
            if ui
                .add(secondary(&format!(
                    "{count} group invitation{} to answer",
                    if count == 1 { "" } else { "s" }
                )))
                .clicked()
            {
                self.home_page = Some(SettingsTab::Friends);
            }
        }
        let people = self.in_people();
        let friends_groups = people && self.people_groups();
        for group in b.conversations.iter().filter(|c| {
            c.kind == "group" && (!people || (friends_groups && is_friends_group(&b, c)))
        }) {
            if let Some(channel) = b.channels.iter().find(|c| c.id == group.channel_id) {
                // The ordinary unread count of the conversation, shown in words as well.
                let (unread, mentions) = self
                    .read_state(&Target::Channel(channel.id.clone()))
                    .map(|read| (read.unread_count, read.mention_count))
                    .unwrap_or_default();
                let clicked = ui
                    .horizontal(|ui| {
                        ui.add_space(6.0);
                        icon(ui, Icon::Users, 28.0, c_muted());
                        let mut text =
                            format!("{}  ·  {} members", channel.name, group.member_ids.len());
                        if self.conversation_has_draft(&Target::Channel(channel.id.clone())) {
                            text = format!("Draft · {text}");
                        }
                        if mentions > 0 {
                            text.push_str(&format!("  ·  {mentions} mentions"));
                        } else if unread > 0 {
                            text.push_str(&format!("  ·  {unread} new"));
                        }
                        let mut label = RichText::new(text).size(font_size(14.0));
                        if unread > 0 {
                            label = label.strong();
                        }
                        ui.selectable_label(
                            self.current == Some(Target::Channel(channel.id.clone())),
                            label,
                        )
                        .clicked()
                    })
                    .inner;
                if clicked {
                    self.select(Target::Channel(channel.id.clone()));
                }
            }
        }
        ui.separator();
    }
    pub(super) fn forum_view(&mut self, ui: &mut egui::Ui, channel: &str) {
        let Some(b) = self.bootstrap.clone() else {
            return;
        };
        let can_post = b
            .channels
            .iter()
            .any(|c| c.id == channel && c.can_send);
        let posts: Vec<_> = b
            .conversations
            .iter()
            .filter(|c| c.kind == "thread" && c.parent_id.as_deref() == Some(channel))
            .filter_map(|thread| {
                b.channels
                    .iter()
                    .find(|c| c.id == thread.channel_id)
                    .map(|child| (thread.clone(), child.clone()))
            })
            .collect();
        // A top bar with the page's one action, inset like the messages. The
        // only way to start a post used to be the header's "+".
        egui::Frame::none()
            .inner_margin(Margin::symmetric(crate::appearance::SPACE_4, crate::appearance::SPACE_3))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(match posts.len() {
                            1 => "1 post".to_owned(),
                            n => format!("{n} posts"),
                        })
                        .color(c_muted()),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if can_post && ui.add(primary("New post")).clicked() {
                            self.open_conversation_create("thread", Some(channel.to_owned()));
                        }
                    });
                });
            });
        if posts.is_empty() {
            ui.add_space(32.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("No posts yet").strong().size(font_size(16.0)));
                ui.label(RichText::new("Start the first discussion.").color(c_muted()));
            });
            return;
        }
        egui::ScrollArea::vertical()
            .id_source("forum-posts")
            .show(ui, |ui| {
                // Full-width rows; the whole row opens the post.
                for (thread, child) in posts {
                    let draft = self.conversation_has_draft(&Target::Channel(child.id.clone()));
                    let author = self
                        .bootstrap
                        .as_ref()
                        .and_then(|b| b.members.iter().find(|u| u.id == thread.owner_id))
                        .map(|u| profile_ui::display_name(u).to_owned());
                    // Reserved first so the hover fill sits under the text.
                    let hover_fill = ui.painter().add(egui::Shape::Noop);
                    let row = egui::Frame::none()
                        .inner_margin(Margin::symmetric(crate::appearance::SPACE_4, crate::appearance::SPACE_3))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(&child.name)
                                        .strong()
                                        .size(font_size(15.0)),
                                );
                                // A chevron says the row opens something.
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(RichText::new("›").size(font_size(18.0)).color(c_muted()));
                                });
                            });
                            let started = author.as_ref().map(|name| format!("Started by {name}"));
                            let mut details: Vec<&str> = started.as_deref().into_iter().collect();
                            if thread.archived {
                                details.push("Archived");
                            }
                            if draft {
                                details.push("Draft");
                            }
                            if !details.is_empty() {
                                ui.label(RichText::new(details.join(" · ")).color(c_muted()));
                            }
                        })
                        .response
                        .interact(Sense::click());
                    if row.hovered() {
                        ui.painter().set(
                            hover_fill,
                            egui::Shape::rect_filled(row.rect, crate::appearance::RADIUS_LG, c_hover()),
                        );
                    }
                    row.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, format!("Open {}", child.name))
                    });
                    if row.clicked() {
                        self.select(Target::Channel(child.id.clone()));
                    }
                    ui.separator();
                }
            });
    }
    pub(super) fn stage_controls(&mut self, ui: &mut egui::Ui, channel: &str) {
        let Some(b) = self.bootstrap.clone() else {
            return;
        };
        if self
            .conversation_info(channel)
            .is_none_or(|c| c.kind != "stage")
        {
            return;
        }
        let own = b
            .stage_members
            .iter()
            .find(|s| s.channel_id == channel && s.user_id == b.user.id);
        let speaker = b.has_permission(PERMISSION_MEMBERS) || own.is_some_and(|s| s.speaker);
        // Inset like the header and tiles, so the stage row lines up with them.
        egui::Frame::none()
            .inner_margin(Margin::symmetric(
                crate::appearance::SPACE_4,
                crate::appearance::SPACE_2,
            ))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(if speaker {
                            "Stage · You can speak"
                        } else {
                            "Stage · You're in the audience"
                        })
                        .color(c_muted()),
                    );
                    if !speaker
                        && ui
                            .add(secondary(if own.is_some_and(|s| s.raised) {
                                "Lower hand"
                            } else {
                                "Request to speak"
                            }))
                            .clicked()
                    {
                        self.admin_request(
                            AdminMethod::Put,
                            format!("/api/stages/{channel}"),
                            json!({"user_id":b.user.id,"raised":!own.is_some_and(|s|s.raised)}),
                            "action:stage".into(),
                        );
                    }
                });
                if b.has_permission(PERMISSION_MEMBERS) {
                    ui.collapsing("Manage speakers", |ui| {
                        for member in b
                            .voice_members
                            .iter()
                            .filter(|v| v.channel_id == channel && v.user.id != b.user.id)
                        {
                            let state = b
                                .stage_members
                                .iter()
                                .find(|s| s.channel_id == channel && s.user_id == member.user.id);
                            ui.horizontal(|ui| {
                                ui.label(format!(
                                    "{}{}",
                                    profile_ui::display_name(&member.user),
                                    if state.is_some_and(|s| s.raised) { " · Hand raised" } else { "" }
                                ));
                                if ui
                                    .add(secondary(if state.is_some_and(|s| s.speaker) {
                                        "Move to audience"
                                    } else {
                                        "Invite to speak"
                                    }))
                                    .clicked()
                                {
                                    self.admin_request(
                                        AdminMethod::Put,
                                        format!("/api/stages/{channel}"),
                                        json!({"user_id":member.user.id,"speaker":!state.is_some_and(|s|s.speaker)}),
                                        "action:stage".into(),
                                    );
                                }
                            });
                        }
                    });
                }
            });
    }
    pub(super) fn stage_listener(&self) -> bool {
        let Some(b) = self.bootstrap.as_ref() else {
            return false;
        };
        let Some(channel) = &self.voice_channel else {
            return false;
        };
        self.conversation_info(channel)
            .is_some_and(|c| c.kind == "stage")
            && !b.has_permission(PERMISSION_MEMBERS)
            && !b
                .stage_members
                .iter()
                .any(|s| s.channel_id == *channel && s.user_id == b.user.id && s.speaker)
    }
    pub(super) fn start_server_event(&mut self) {
        if let Some(channel) = self
            .bootstrap
            .as_ref()
            .filter(|b| b.has_permission(PERMISSION_CHANNELS))
            .and_then(|b| b.channels.iter().find(|c| self.community_channel(c)))
        {
            self.admin_ui.event_draft = Some(ScheduledEvent {
                name: String::new(),
                channel_id: channel.id.clone(),
                starts_at: unix_time() + 3600,
                ends_at: unix_time() + 7200,
                ..Default::default()
            });
            self.admin_ui.event_start.clear();
            self.admin_ui.event_end.clear();
        }
    }
    pub(super) fn events_page(&mut self, ui: &mut egui::Ui) {
        crate::settings_ui::page_heading(ui, "Events", "Upcoming events in this community.");
        let Some(b) = self.bootstrap.clone() else {
            return;
        };
        if b.has_permission(PERMISSION_CHANNELS) && ui.button("Create event").clicked() {
            self.start_server_event();
        }
        for event in &b.scheduled_events {
            ui.push_id(&event.id, |ui| {
                egui::Frame::none()
                    .fill(c_card())
                    .rounding(8.0)
                    .inner_margin(Margin::same(16.0))
                    .show(ui, |ui| {
                        ui.label(RichText::new(&event.name).size(font_size(18.0)).strong());
                        ui.label(&event.description);
                        ui.label(
                            chrono::DateTime::from_timestamp(event.starts_at as i64, 0)
                                .map(|d| {
                                    d.with_timezone(&chrono::Local)
                                        .format("%d %b %Y · %H:%M")
                                        .to_string()
                                })
                                .unwrap_or_default(),
                        );
                        ui.label(format!("{} interested", event.interested.len()));
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .button(if event.interested.contains(&b.user.id) {
                                    "Not Interested"
                                } else {
                                    "Interested"
                                })
                                .clicked()
                            {
                                self.admin_request(
                                    AdminMethod::Post,
                                    format!("/api/scheduled-events/{}/interest", event.id),
                                    Value::Null,
                                    "action:event:interest".into(),
                                );
                            }
                            if ui.button("Open channel").clicked() {
                                self.select(Target::Channel(event.channel_id.clone()));
                                self.settings_open = false;
                            }
                            if b.has_permission(PERMISSION_CHANNELS) {
                                if ui.button("Edit").clicked() {
                                    self.admin_ui.event_draft = Some(event.clone());
                                    self.admin_ui.event_start.clear();
                                    self.admin_ui.event_end.clear();
                                }
                                // Cancelling removes the event for everyone, so
                                // it is red and asks once.
                                let confirm_id = egui::Id::new(("cancel-event-confirm", &event.id));
                                let confirming = ui.data(|d| d.get_temp::<bool>(confirm_id).unwrap_or(false));
                                if !confirming {
                                    if ui
                                        .add(egui::Button::new(RichText::new("Cancel event…").color(c_bad())).frame(false))
                                        .clicked()
                                    {
                                        ui.data_mut(|d| d.insert_temp(confirm_id, true));
                                    }
                                } else {
                                    if ui.add(danger("Cancel event")).clicked() {
                                        ui.data_mut(|d| d.remove::<bool>(confirm_id));
                                        self.admin_request(
                                            AdminMethod::Delete,
                                            format!("/api/scheduled-events/{}", event.id),
                                            Value::Null,
                                            "action:event".into(),
                                        );
                                    }
                                    if ui.add(secondary("Keep event")).clicked() {
                                        ui.data_mut(|d| d.remove::<bool>(confirm_id));
                                    }
                                }
                            }
                        });
                    });
                ui.add_space(8.0);
            });
        }
        if let Some(draft) = self.admin_ui.event_draft.as_mut() {
            ui.separator();
            ui.label("Event Details");
            ui.add(
                egui::TextEdit::singleline(&mut draft.name)
                    .char_limit(100)
                    .hint_text(crate::app::hint("Event name"))
                    .desired_width(f32::INFINITY),
            );
            ui.add(
                egui::TextEdit::multiline(&mut draft.description)
                    .char_limit(1000)
                    .hint_text(crate::app::hint("Description"))
                    .desired_width(f32::INFINITY),
            );
            egui::ComboBox::from_id_source("event-channel")
                .selected_text(
                    b.channels
                        .iter()
                        .find(|c| c.id == draft.channel_id)
                        .map(|c| c.name.as_str())
                        .unwrap_or("Choose channel"),
                )
                .show_ui(ui, |ui| {
                    for c in b.channels.iter().filter(|c| {
                        c.voice_parent_id.is_none()
                            && b.conversations
                                .iter()
                                .find(|i| i.channel_id == c.id)
                                .is_none_or(|i| {
                                    !matches!(i.kind.as_str(), "group" | "group_voice" | "thread")
                                })
                    }) {
                        ui.selectable_value(&mut draft.channel_id, c.id.clone(), &c.name);
                    }
                });
            let mut dates_valid = true;
            for (label, time, date) in [
                (
                    "Start",
                    &mut draft.starts_at,
                    &mut self.admin_ui.event_start,
                ),
                ("End", &mut draft.ends_at, &mut self.admin_ui.event_end),
            ] {
                if date.is_empty() {
                    *date = chrono::DateTime::from_timestamp(*time as i64, 0)
                        .map(|d| {
                            d.with_timezone(&chrono::Local)
                                .format("%Y-%m-%d %H:%M")
                                .to_string()
                        })
                        .unwrap_or_default();
                }
                ui.horizontal(|ui| {
                    ui.label(label);
                    ui.text_edit_singleline(date);
                });
                use chrono::TimeZone;
                if let Some(at) = chrono::NaiveDateTime::parse_from_str(date, "%Y-%m-%d %H:%M")
                    .ok()
                    .and_then(|local| chrono::Local.from_local_datetime(&local).single())
                {
                    *time = at.timestamp().max(0) as u64;
                } else {
                    dates_valid = false;
                }
            }
            ui.label(
                RichText::new(
                    "Event details are visible to members who can access the selected channel.",
                )
                .color(c_muted()),
            );
            let submitted = draft.clone();
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        !submitted.name.trim().is_empty()
                            && dates_valid
                            && submitted.starts_at > unix_time()
                            && submitted.ends_at > submitted.starts_at,
                        primary("Save event"),
                    )
                    .clicked()
                {
                    self.admin_request(
                        AdminMethod::Post,
                        "/api/scheduled-events".into(),
                        serde_json::to_value(submitted).unwrap(),
                        "action:event".into(),
                    );
                }
                if ui.button("Discard").clicked() {
                    self.admin_ui.event_draft = None;
                }
            });
        }
    }
}

/// "Group settings" or "Thread settings": one name for the dialog and the
/// button that opens it (both said "Conversation Settings").
fn settings_title(kind: &str) -> &'static str {
    match kind {
        "group" => "Group settings",
        "thread" => "Thread settings",
        _ => "Settings",
    }
}

/// A small semibold caption above a field, like the other forms.
fn field_label(ui: &mut egui::Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .size(font_size(crate::appearance::TEXT_CAPTION))
            .color(c_muted())
            .family(egui::FontFamily::Name("Relay Semibold".into()))
            .strong(),
    );
    ui.add_space(crate::appearance::SPACE_2 / 2.0);
}
