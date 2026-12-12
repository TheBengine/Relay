fn member_rank(bootstrap: &Bootstrap, user: &str) -> u32 {
    match bootstrap
        .members
        .iter()
        .find(|m| m.id == user)
        .map(|m| m.role.as_str())
        .unwrap_or("member")
    {
        "admin" => 1002,
        "moderator" => 1001,
        _ => bootstrap
            .member_roles
            .iter()
            .find(|m| m.user_id == user)
            .map(|m| {
                bootstrap
                    .roles
                    .iter()
                    .filter(|r| m.role_ids.contains(&r.id))
                    .map(|r| r.position)
                    .max()
                    .unwrap_or(0)
            })
            .unwrap_or(0),
    }
}
impl RelayApp {
    pub(super) fn role_badges(&self, ui: &mut egui::Ui, user: &str) {
        let Some(b) = self.bootstrap.as_ref() else {
            return;
        };
        let Some(assignment) = b.member_roles.iter().find(|m| m.user_id == user) else {
            return;
        };
        ui.horizontal_wrapped(|ui| {
            for role in b
                .roles
                .iter()
                .filter(|r| assignment.role_ids.contains(&r.id))
            {
                egui::Frame::none()
                    .fill(c_card())
                    .rounding(12.0)
                    .inner_margin(Margin::symmetric(8.0, 3.0))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(format!("● {}", role.name))
                                .color(profile_ui::profile_color(role.color))
                                .size(font_size(11.0)),
                        );
                    });
            }
        });
    }
    fn custom_roles_ui(&mut self, ui: &mut egui::Ui, bootstrap: &Bootstrap) {
        self.ensure_admin_data("roles", "/api/roles");
        crate::settings_ui::page_heading(
            ui,
            "Roles",
            "Create roles, colors and permissions. Higher positions rank above lower ones.",
        );
        ui.label("Built-in administrator and moderator ranks stay above custom roles. Delegated role managers can manage only lower roles and permissions they already hold.");
        let pending = self
            .admin_requests
            .values()
            .any(|key| key == "action:roles");
        let mut create = false;
        ui.add_enabled_ui(!pending, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.admin_ui.custom_role_name)
                        .char_limit(64)
                        .hint_text(crate::app::hint("New role name")),
                );
                create = ui
                    .add_enabled(
                        !self.admin_ui.custom_role_name.trim().is_empty()
                            && member_rank(bootstrap, &bootstrap.user.id) > 1,
                        primary("Create role"),
                    )
                    .clicked();
            });
        });
        if create {
            let role = CommunityRole {
                name: self.admin_ui.custom_role_name.trim().into(),
                color: 0x5865f2,
                position: 1,
                permissions: 15,
                ..Default::default()
            };
            self.admin_request(
                AdminMethod::Post,
                "/api/roles".into(),
                json!(role),
                "action:roles".into(),
            );
            self.admin_ui.custom_role_name.clear();
        }
        let roles = self
            .admin_data
            .get("roles")
            .cloned()
            .and_then(|data| serde_json::from_value::<Vec<CommunityRole>>(data).ok())
            .unwrap_or_else(|| bootstrap.roles.clone());
        for role in roles {
            ui.add_space(12.0);
            let mut save = None;
            let mut remove = false;
            let own_rank = member_rank(bootstrap, &bootstrap.user.id);
            let editable = role.position < own_rank
                && (bootstrap.has_permission(PERMISSION_ADMIN)
                    || role.permissions & !bootstrap.permissions == 0);
            let draft = self
                .admin_ui
                .custom_role_edits
                .entry(role.id.clone())
                .or_insert_with(|| role.clone());
            egui::CollapsingHeader::new(RichText::new(&role.name).color(profile_ui::profile_color(role.color))).id_source(("custom-role",&role.id)).default_open(false).show(ui,|ui| {
                ui.add_enabled_ui(!pending && editable, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut draft.name).char_limit(64).desired_width(240.0));
                        profile_ui::profile_color_editor(ui,"Role color",&mut draft.color);
                        ui.label("Role rank");ui.add(egui::DragValue::new(&mut draft.position).clamp_range(1..=own_rank.saturating_sub(1).clamp(1,1000)));
                    });
                    ui.add_space(10.0);
                    role_templates::section(ui,&role.id,bootstrap.member_roles.iter().filter(|m|m.role_ids.contains(&role.id)).count(),draft,role_templates::grantable(|bit|bootstrap.has_permission(bit)),role_templates::lock_reason(pending,editable));
                    ui.add_space(6.0);
                    for (bit,label) in role_templates::PERMISSION_LABELS {
                        let mut enabled=draft.permissions & bit != 0;
                        if ui.add_enabled(bootstrap.has_permission(bit),egui::Checkbox::new(&mut enabled,label)).changed(){if enabled {draft.permissions|=bit;}else{draft.permissions&=!bit;}}
                    }
                    ui.horizontal_wrapped(|ui| {
                        if ui.add_enabled(draft!=&role && draft.valid(),primary("Save changes")).clicked(){save=Some(draft.clone());}
                        if ui.add_enabled(draft!=&role,secondary("Reset")).clicked(){*draft=role.clone();}
                        if ui.add(secondary("Delete role")).clicked(){self.admin_ui.role_delete=Some(role.id.clone());}
                    });
                    if self.admin_ui.role_delete.as_ref()==Some(&role.id) {
                        ui.label(RichText::new("Delete this role and its assignments? Channel overrides for it will also be removed.").color(c_bad()));
                        ui.horizontal_wrapped(|ui| {
                            remove=ui.add(danger("Confirm delete")).clicked();
                            if ui.add(secondary("Cancel")).clicked(){self.admin_ui.role_delete=None;}
                        });
                    }
                });
            });
            if let Some(draft) = save {
                self.admin_request(
                    AdminMethod::Put,
                    format!("/api/roles/{}", role.id),
                    json!(draft),
                    "action:roles".into(),
                );
            }
            if remove {
                self.admin_request(
                    AdminMethod::Delete,
                    format!("/api/roles/{}", role.id),
                    Value::Null,
                    "action:roles".into(),
                );
            }
        }
        if ui.add(secondary("Refresh roles")).clicked() {
            self.refresh_admin_data("roles", "/api/roles");
        }
        crate::settings_ui::divider(ui);
        crate::settings_ui::nav_group(ui, "ASSIGN ROLES");
        for user in &bootstrap.members {
            self.member_custom_roles_ui(ui, bootstrap, &user.id, profile_ui::display_name(user));
        }
    }
    fn member_custom_roles_ui(
        &mut self,
        ui: &mut egui::Ui,
        bootstrap: &Bootstrap,
        user_id: &str,
        name: &str,
    ) {
        if !bootstrap.has_permission(PERMISSION_ROLES) || bootstrap.roles.is_empty() {
            return;
        }
        let baseline = bootstrap
            .member_roles
            .iter()
            .find(|entry| entry.user_id == user_id)
            .map(|entry| entry.role_ids.clone())
            .unwrap_or_default();
        let own_rank = member_rank(bootstrap, &bootstrap.user.id);
        let targetable = (bootstrap.user.role == "admin"
            || (user_id != bootstrap.user.id && own_rank > member_rank(bootstrap, user_id)))
            && bootstrap
                .roles
                .iter()
                .filter(|r| baseline.contains(&r.id))
                .all(|r| {
                    r.position < own_rank
                        && (bootstrap.has_permission(PERMISSION_ADMIN)
                            || r.permissions & !bootstrap.permissions == 0)
                });
        let draft = self
            .admin_ui
            .member_role_edits
            .entry(user_id.into())
            .or_insert_with(|| baseline.clone());
        let mut save = None;
        ui.push_id(("member-custom-roles", user_id), |ui| {
            // A short line under the person: their custom roles at a glance,
            // the checkboxes only when opened.
            let assigned: Vec<&str> = bootstrap
                .roles
                .iter()
                .filter(|role| baseline.contains(&role.id))
                .map(|role| role.name.as_str())
                .collect();
            let title = if assigned.is_empty() {
                "Custom roles: none".to_owned()
            } else {
                format!("Custom roles: {}", assigned.join(", "))
            };
            let _ = name;
            egui::CollapsingHeader::new(RichText::new(title).color(c_muted()))
                .id_source(("member-custom-roles-open", user_id))
                .show(ui, |ui| {
                for role in &bootstrap.roles {
                    let mut assigned = draft.contains(&role.id);
                    if ui
                        .add_enabled(
                            targetable
                                && role.position < own_rank
                                && (bootstrap.has_permission(PERMISSION_ADMIN)
                                    || role.permissions & !bootstrap.permissions == 0),
                            egui::Checkbox::new(
                                &mut assigned,
                                RichText::new(&role.name)
                                    .color(profile_ui::profile_color(role.color)),
                            ),
                        )
                        .changed()
                    {
                        if assigned {
                            draft.push(role.id.clone());
                        } else {
                            draft.retain(|id| id != &role.id);
                        }
                    }
                }
                let pending = self
                    .admin_requests
                    .values()
                    .any(|key| key == "action:roles");
                if ui
                    .add_enabled(
                        targetable && !pending && *draft != baseline,
                        primary("Save roles"),
                    )
                    .clicked()
                {
                    save = Some(draft.clone());
                }
                if ui
                    .add_enabled(!pending && *draft != baseline, secondary("Reset"))
                    .clicked()
                {
                    *draft = baseline;
                }
            });
        });
        if let Some(role_ids) = save {
            self.admin_request(
                AdminMethod::Put,
                format!("/api/members/{user_id}/roles"),
                json!(MemberRoles {
                    user_id: user_id.into(),
                    role_ids
                }),
                "action:roles".into(),
            );
        }
    }
    fn audit_log_ui(&mut self, ui: &mut egui::Ui, bootstrap: &Bootstrap) {
        crate::settings_ui::page_heading(ui,"Audit log","Recent role, member and server administration. Conversation content is not recorded here.");
        self.ensure_admin_data("audit", "/api/audit-log");
        let records = self
            .admin_data
            .get("audit")
            .cloned()
            .and_then(|data| serde_json::from_value::<Vec<AuditEntry>>(data).ok())
            .unwrap_or_default();
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), crate::appearance::CONTROL_HEIGHT),
            Layout::left_to_right(Align::Center),
            |ui| {
            ui.label(
                RichText::new(format!("{} recent actions", records.len())).color(c_muted()),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(secondary("Refresh")).clicked() {
                    self.refresh_admin_data("audit", "/api/audit-log");
                }
            });
            },
        );
        ui.add_space(crate::appearance::SPACE_2);
        if records.is_empty() {
            ui.add_space(crate::appearance::SPACE_4);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("No actions recorded yet").strong());
                ui.label(
                    RichText::new("Changes to roles, members, channels and settings show up here.")
                        .color(c_muted()),
                );
            });
        }
        // One readable row per action: who did what, to what, and when. The raw
        // action name, target ID and exact time are one hover away.
        for entry in records {
            let actor = bootstrap
                .members
                .iter()
                .find(|user| user.id == entry.actor_id)
                .map(profile_ui::display_name)
                .unwrap_or("A former member");
            let target = audit_target_name(bootstrap, &entry.target_id);
            let sentence = audit_sentence(actor, &entry.action, target.as_deref());
            let row = ui
                .horizontal(|ui| {
                    ui.set_min_height(36.0);
                    ui.add(egui::Label::new(sentence).wrap(true));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(audit_time(&entry.created_at)).color(c_muted()));
                    });
                })
                .response;
            row.on_hover_text(format!(
                "{} · {} · {}",
                entry.action, entry.target_id, entry.created_at
            ));
            ui.separator();
        }
    }
    pub(super) fn member_role_color(&self, user: &User) -> Color32 {
        let Some(bootstrap) = &self.bootstrap else {
            return c_text();
        };
        let assignments = bootstrap
            .member_roles
            .iter()
            .find(|entry| entry.user_id == user.id);
        bootstrap
            .roles
            .iter()
            .filter(|role| {
                role.color != 0
                    && assignments.is_some_and(|entry| entry.role_ids.contains(&role.id))
            })
            .max_by_key(|role| role.position)
            .map(|role| profile_ui::profile_color(role.color))
            .unwrap_or_else(c_text)
    }
}

/// A channel, role or member name for an audit target ID, when it still exists.
fn audit_target_name(bootstrap: &Bootstrap, id: &str) -> Option<String> {
    if let Some(channel) = bootstrap.channels.iter().find(|c| c.id == id) {
        return Some(format!("#{}", channel.name));
    }
    if let Some(member) = bootstrap.members.iter().find(|u| u.id == id) {
        return Some(profile_ui::display_name(member).to_owned());
    }
    bootstrap
        .roles
        .iter()
        .find(|r| r.id == id)
        .map(|r| format!("the {} role", r.name))
}

/// "Alex pinned a message in #general" from an action like `message.pinned`.
/// Unknown actions fall back to their readable words.
fn audit_sentence(actor: &str, action: &str, target: Option<&str>) -> String {
    let (verb, needs_target) = match action {
        "message.pinned" => ("pinned a message in", true),
        "message.unpinned" => ("unpinned a message in", true),
        "message.deleted" => ("deleted a message in", true),
        "channel.created" => ("created", true),
        "channel.updated" => ("edited", true),
        "channel.deleted" => ("deleted a channel", false),
        "channel.moved" => ("moved", true),
        "channel.permissions.updated" => ("changed permissions for", true),
        "category.created" => ("created a category", false),
        "category.updated" => ("renamed a category", false),
        "category.deleted" => ("deleted a category", false),
        "category.moved" => ("moved a category", false),
        "conversation.created" => ("started", true),
        "role.created" => ("created", true),
        "role.updated" => ("edited", true),
        "role.deleted" => ("deleted a role", false),
        "member.roles.updated" => ("changed the roles of", true),
        "member.updated" => ("updated", true),
        "account.joined" => ("joined the server", false),
        "account.linked" => ("linked a Relay account", false),
        "account.unlinked" => ("unlinked a Relay account", false),
        "invite.created" => ("created an invitation", false),
        "invite.revoked" => ("revoked an invitation", false),
        "password.reset_code_created" => ("created a password reset code for", true),
        "password.recovery_code_created" => ("created a recovery code for", true),
        "password.reset_used" => ("reset their password", false),
        "report.resolved" => ("resolved a report", false),
        "server.updated" => ("changed the server settings", false),
        "server.protection" => ("changed the server's encryption setting", false),
        "asset.saved" => ("uploaded an emoji or image", false),
        "asset.renamed" => ("renamed an emoji or sticker", false),
        "asset.removed" => ("removed an emoji or image", false),
        "event.saved" => ("saved an event", false),
        "event.deleted" => ("deleted an event", false),
        "stage.speaker" => ("changed who can speak on", true),
        "discord.policy.updated" => ("changed the Discord import settings", false),
        _ if action.starts_with("hosting.") || action.starts_with("takeover.") => {
            ("changed who hosts the server", false)
        }
        _ if action.starts_with("replica.") => ("changed the server's backup copies", false),
        _ => {
            return format!("{actor}: {}", action.replace(['.', '_'], " "));
        }
    };
    match (needs_target, target) {
        (true, Some(target)) => format!("{actor} {verb} {target}"),
        (true, None) => {
            let gone = if action.starts_with("role.") {
                "a deleted role"
            } else if action.starts_with("member.") || action.starts_with("password.") {
                "a former member"
            } else {
                "a deleted channel"
            };
            format!("{actor} {verb} {gone}")
        }
        (false, _) => format!("{actor} {verb}"),
    }
}

/// "14:06" today, "Yesterday 14:06", or "3 Dec 14:06".
fn audit_time(time: &str) -> String {
    let Ok(value) = chrono::DateTime::parse_from_rfc3339(time) else {
        return time.to_owned();
    };
    let local = value.with_timezone(&chrono::Local);
    let today = chrono::Local::now().date_naive();
    match today.signed_duration_since(local.date_naive()).num_days() {
        0 => local.format("Today %H:%M").to_string(),
        1 => local.format("Yesterday %H:%M").to_string(),
        _ => local.format("%-d %b %H:%M").to_string(),
    }
}

#[cfg(test)]
mod audit_tests {
    use super::audit_sentence;

    #[test]
    fn audit_rows_read_as_sentences() {
        assert_eq!(
            audit_sentence("Alex", "message.pinned", Some("#general")),
            "Alex pinned a message in #general"
        );
        assert_eq!(audit_sentence("Alex", "role.deleted", None), "Alex deleted a role");
        assert_eq!(
            audit_sentence("Alex", "channel.updated", None),
            "Alex edited a deleted channel"
        );
        assert_eq!(audit_sentence("Mira", "future.thing_done", None), "Mira: future thing done");
    }
}
