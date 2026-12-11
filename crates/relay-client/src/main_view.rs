//! R8.2: the server rail and the main view, moved unchanged out of `app.rs`;
//! only the methods' visibility became `pub(super)`.
use super::*;

impl RelayApp {
    pub(super) fn rail(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("server-rail")
            // The frame's 8-point margins make up the rest of the rail.
            .exact_width(crate::appearance::RAIL_WIDTH - 16.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                // One surface with the channel column, as in Fluxer.
                egui::Frame::none()
                    .fill(c_panel())
                    .inner_margin(Margin::symmetric(8.0, 12.0)),
            )
            .show(ctx, |ui| {
                ui.set_enabled(!self.modal_open());
                ui.vertical_centered(|ui| {
                    use crate::appearance::{RAIL_GAP, RAIL_ICON, RAIL_SLOT};
                    let (slot, response) =
                        ui.allocate_exact_size(Vec2::splat(RAIL_SLOT), Sense::click());
                    let rect = Rect::from_center_size(slot.center(), Vec2::splat(RAIL_ICON));
                    let home = !self.selected_nav;
                    let lit = fade(
                        ui.ctx(),
                        response.id.with("shape"),
                        response.hovered() || home,
                    );
                    rail_bar(ui, slot, response.id, home, response.hovered(), false);
                    ui.painter().rect_filled(
                        rect,
                        rail_rounding(lit),
                        if home { c_accent() } else { c_card() },
                    );
                    draw_icon(ui.painter(), rect.shrink(10.0), Icon::Chat, c_text());
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, crate::i18n::tr("rail-direct-messages"))
                    });
                    if response.on_hover_text(crate::i18n::tr("rail-direct-messages")).clicked() {
                        if self.central_account.account.is_some() {
                            self.open_people();
                        } else {
                            self.selected_nav = false;
                            self.home_page = Some(SettingsTab::Friends);
                        }
                    }
                    ui.add_space(RAIL_GAP);
                    self.streamer_rail_marker(ui);
                    ui.separator();
                    ui.add_space(RAIL_GAP);
                    // The user box of the channel column runs under the rail.
                    let under_box = user_box_top(ctx)
                        .map_or(0.0, |top| (ui.max_rect().bottom() - top).max(0.0));
                    egui::ScrollArea::vertical()
                        .id_source("community-rail")
                        .max_height((ui.available_height() - 50.0 - under_box).max(80.0))
                        .show(ui, |ui| {
                            let saved = self.prefs.communities.clone();
                            for community in saved {
                                if self.people_url().as_deref() == Some(community.url.as_str()) {
                                    continue;
                                }
                                let current = community.url == self.login.url && self.selected_nav;
                                let unread: u64 = if community.url == self.login.url {
                                    self.bootstrap
                                        .as_ref()
                                        .map(|bootstrap| {
                                            bootstrap
                                                .read_states
                                                .iter()
                                                .map(|read| read.unread_count)
                                                .sum()
                                        })
                                        .unwrap_or_default()
                                } else {
                                    self.community_reads
                                        .get(&community.url)
                                        .map(|reads| {
                                            reads.iter().map(|read| read.unread_count).sum()
                                        })
                                        .unwrap_or_default()
                                };
                                let name = if community.name.is_empty() {
                                    community.url.as_str()
                                } else {
                                    community.name.as_str()
                                };
                                let (slot, response) =
                                    ui.allocate_exact_size(Vec2::splat(RAIL_SLOT), Sense::click());
                                let rect =
                                    Rect::from_center_size(slot.center(), Vec2::splat(RAIL_ICON));
                                let lit = fade(
                                    ui.ctx(),
                                    response.id.with("shape"),
                                    current || response.hovered(),
                                );
                                rail_bar(
                                    ui,
                                    slot,
                                    response.id,
                                    current,
                                    response.hovered(),
                                    unread > 0,
                                );
                                ui.painter().rect_filled(
                                    rect,
                                    rail_rounding(lit),
                                    if current { c_accent() } else { c_card() },
                                );
                                let initials: String = name
                                    .split_whitespace()
                                    .take(2)
                                    .filter_map(|word| word.chars().next())
                                    .collect();
                                ui.painter().text(
                                    rect.center(),
                                    Align2::CENTER_CENTER,
                                    initials,
                                    FontId::proportional(font_size(17.0)),
                                    c_text(),
                                );
                                if let Some(texture) = self.saved_server_icon(ctx, &community) {
                                    egui::Image::new((texture.id(), rect.size()))
                                        .rounding(rail_rounding(lit))
                                        .paint_at(ui, rect);
                                }
                                if unread > 0 {
                                    unread_badge(
                                        ui,
                                        Pos2::new(rect.right() - 5.0, rect.bottom() - 5.0),
                                        unread,
                                        false,
                                    );
                                }
                                let status = self.community_status(&community.url);
                                let status_text = match status {
                                    ConnectionStatus::SignInRequired => "Sign in to reconnect",
                                    ConnectionStatus::Reconnecting => "Reconnecting…",
                                    ConnectionStatus::Offline => "Offline",
                                    ConnectionStatus::Connected
                                        if self.communities.iter().any(|live| {
                                            live.url == community.url && live.current
                                        }) =>
                                    {
                                        "Active community"
                                    }
                                    ConnectionStatus::Connected => "Signed in",
                                };
                                if status != ConnectionStatus::Connected {
                                    let badge = Pos2::new(rect.right() - 5.0, rect.top() + 5.0);
                                    ui.painter().circle_filled(badge, 8.0, c_rail());
                                    ui.painter().circle_filled(
                                        badge,
                                        6.0,
                                        if status == ConnectionStatus::SignInRequired {
                                            c_bad()
                                        } else {
                                            Color32::from_rgb(240, 178, 50)
                                        },
                                    );
                                    ui.painter().text(
                                        badge,
                                        egui::Align2::CENTER_CENTER,
                                        if status == ConnectionStatus::SignInRequired {
                                            "!"
                                        } else {
                                            "…"
                                        },
                                        egui::FontId::proportional(11.0),
                                        Color32::BLACK,
                                    );
                                }
                                response.widget_info(|| {
                                    egui::WidgetInfo::selected(
                                        egui::WidgetType::Button,
                                        current,
                                        format!("{name} · {status_text}"),
                                    )
                                });
                                let response = response.on_hover_text(format!(
                                    "{name}\n{}\n{status_text}",
                                    community.url,
                                ));
                                if response.clicked() {
                                    self.switch_community(community.url.clone());
                                }
                                response.context_menu(|ui| {
                                    self.saved_server_context_menu(ui, &community)
                                });
                                ui.add_space(RAIL_GAP);
                            }
                        });
                    ui.add_space(12.0);
                    if icon_button(ui, Icon::Plus, false, "Connect to another server").clicked() {
                        self.open_community_dialog();
                    }
                });
            });
    }

    pub(super) fn main_view(&mut self, ctx: &egui::Context) {
        self.people_call_notice(ctx);
        self.private_call_panel(ctx);
        if self.home_page.is_some() {
            self.desktop_home(ctx);
            return;
        }
        let (name, topic, is_voice) = self.current_name();
        let voice_parent = self.current_voice_text_parent();
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(c_bg()))
            .show(ctx, |ui| {
                ui.set_enabled(!self.modal_open());
                egui::TopBottomPanel::top("channel-header")
                    .exact_height(crate::appearance::HEADER_HEIGHT - 24.0)
                    .frame(egui::Frame::none().inner_margin(Margin::symmetric(16.0, 12.0)))
                    .show_inside(ui, |ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let create_in_channel = self.current.as_ref().and_then(|target| {
                                let Target::Channel(id) = target else {
                                    return None;
                                };
                                self.bootstrap.as_ref().and_then(|b| {
                                    b.channels
                                        .iter()
                                        .find(|channel| channel.id == *id)
                                        .filter(|channel| {
                                            channel.kind == "text" && channel.can_send
                                        })
                                        .filter(|_| {
                                            self.conversation_info(id).is_none_or(|info| {
                                                !matches!(info.kind.as_str(), "group" | "thread")
                                            })
                                        })
                                        .map(|_| id.clone())
                                })
                            });
                            if let Some(parent) = create_in_channel {
                                if icon_button(ui, Icon::Plus, false, "Create thread or post")
                                    .clicked()
                                {
                                    self.open_conversation_create("thread", Some(parent));
                                }
                            }
                            if self.bootstrap.as_ref().is_some_and(|b| {
                                b.server_presentation
                                    .system_channel_id
                                    .as_ref()
                                    .is_some_and(|id| {
                                        self.current == Some(Target::Channel(id.clone()))
                                    })
                            }) && ui.small_button("Community notices").clicked()
                            {
                                self.open_system_notices();
                            }
                            if let Some(parent) = &voice_parent {
                                if icon_button(ui, Icon::Close, false, "Close voice text chat")
                                    .clicked()
                                {
                                    self.select(Target::Channel(parent.id.clone()));
                                }
                            }
                            if self
                                .bootstrap
                                .as_ref()
                                .is_some_and(|b| b.has_permission(PERMISSION_CHANNELS))
                                && matches!(self.current, Some(Target::Channel(_)))
                                && icon_button(ui, Icon::More, false, "Edit Channel").clicked()
                            {
                                if let Some(Target::Channel(id)) = self.current.clone() {
                                    if let Some(channel) = self
                                        .bootstrap
                                        .as_ref()
                                        .and_then(|b| b.channels.iter().find(|c| c.id == id))
                                        .cloned()
                                    {
                                        self.open_channel_settings(channel);
                                    }
                                }
                            }
                            // Discord puts the call button in every DM header.
                            if let Some(Target::Direct(peer)) = self.current.clone() {
                                let friend = self.bootstrap.as_ref().is_some_and(|b| {
                                    b.social.friends.contains(&peer) && !b.social.blocked.contains(&peer)
                                });
                                let in_call = self.voice_channel.is_some() || self.joining_voice.is_some();
                                if friend
                                    && ui
                                        .add_enabled_ui(!in_call, |ui| {
                                            icon_button(ui, Icon::Phone, false, "Start voice call")
                                        })
                                        .inner
                                        .on_disabled_hover_text("Leave your current call first")
                                        .clicked()
                                {
                                    self.start_friend_call(&peer);
                                }
                            }
                            if !matches!(self.current, Some(Target::Direct(_)))
                                && icon_button(
                                    ui,
                                    Icon::Users,
                                    if self.members_compact {
                                        self.compact_members_open
                                    } else if is_voice {
                                        self.show_voice_members
                                    } else {
                                        self.show_members
                                    },
                                    "Show members",
                                )
                                .clicked()
                            {
                                if self.members_compact {
                                    self.compact_members_open = !self.compact_members_open;
                                } else if is_voice {
                                    self.show_voice_members = !self.show_voice_members;
                                } else {
                                    self.show_members = !self.show_members;
                                }
                            }
                            if matches!(self.current, Some(Target::Channel(_)))
                                && self.has_chat_capability("pins-v1")
                                && icon_button(ui, Icon::Pin, self.pins.open, "Pinned messages · Ctrl+P")
                                    .clicked()
                            {
                                self.pins.open = true;
                                self.request_pins();
                            }
                            if !is_voice
                                && icon_button(
                                    ui,
                                    Icon::Search,
                                    self.history_search_open || !self.search.is_empty(),
                                    "Search history · Ctrl+F",
                                )
                                .clicked()
                            {
                                self.history_search_open = true;
                                ctx.memory_mut(|memory| {
                                    memory.request_focus(egui::Id::new("history-search"))
                                });
                            }
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                if is_voice || voice_parent.is_some() {
                                    icon(ui, Icon::Headphones, 22.0, c_muted());
                                } else if matches!(self.current, Some(Target::Direct(_))) {
                                    icon(ui, Icon::Chat, 22.0, c_muted());
                                } else {
                                    // Groups, threads, forums and announcements show
                                    // their own mark, like their rows in the list.
                                    let kind = match &self.current {
                                        Some(Target::Channel(id)) => {
                                            self.conversation_info(id).map(|info| info.kind.as_str())
                                        }
                                        _ => None,
                                    };
                                    match header_mark(kind) {
                                        Some(mark) => icon(ui, mark, 22.0, c_muted()),
                                        None => {
                                            ui.label(
                                                RichText::new("#")
                                                    .size(font_size(25.0))
                                                    .color(c_muted()),
                                            );
                                        }
                                    }
                                }
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&name)
                                            .size(font_size(16.0))
                                            .family(egui::FontFamily::Name("Relay Semibold".into()))
                                            .strong(),
                                    )
                                    .truncate(true),
                                );
                                // The topic truncates, so it only needs room for a few words.
                                if !topic.is_empty() && ui.available_width() > 160.0 {
                                    ui.separator();
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&topic)
                                                .size(font_size(12.0))
                                                .color(c_muted()),
                                        )
                                        .truncate(true),
                                    );
                                }
                            });
                        });
                    });
                if !is_voice && (self.history_search_open || !self.search.is_empty()) {
                    self.history_search_panel(ui);
                }
                if self.error.is_some()
                    || self.notice.is_some()
                    || self.connection_status != ConnectionStatus::Connected
                {
                    egui::TopBottomPanel::bottom("connection-status")
                        .frame(
                            egui::Frame::none()
                                .fill(c_panel())
                                .inner_margin(Margin::symmetric(16.0, 8.0)),
                        )
                        .show_inside(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                if let Some(error) = self.error.clone() {
                                    ui.label(
                                        RichText::new(&error).size(font_size(12.0)).color(c_bad()),
                                    );
                                    if self.encryption_ui.status.status == error
                                        && ui.small_button("Set up private chat").clicked()
                                    {
                                        self.settings_tab = SettingsTab::Encryption;
                                        self.settings_open = true;
                                        self.send(Command::CryptoRefresh);
                                    }
                                    if let Some(channel) = self.voice_retry_target() {
                                        if ui.small_button("Try call again")
                                            .on_hover_text("Join the same voice room again. Your microphone opens when you join.")
                                            .clicked()
                                        {
                                            self.join_voice(channel);
                                        }
                                    }
                                    if ui.small_button("Dismiss").clicked() {
                                        self.error = None;
                                        self.voice_retry = None;
                                    }
                                } else if self.connection_status != ConnectionStatus::Connected {
                                    ui.label(
                                        RichText::new(match self.connection_status {
                                            ConnectionStatus::Reconnecting => {
                                                "Reconnecting… Your draft is safe."
                                            }
                                            ConnectionStatus::Offline => {
                                                "Server unavailable. Retrying…"
                                            }
                                            ConnectionStatus::SignInRequired => {
                                                "Sign in again to reconnect."
                                            }
                                            ConnectionStatus::Connected => "Connected",
                                        })
                                        .size(font_size(12.0))
                                        .color(c_accent()),
                                    );
                                    if self.connection_status == ConnectionStatus::SignInRequired
                                        && ui.small_button("Sign in to reconnect").clicked()
                                    {
                                        if self.in_people() {
                                            self.open_people();
                                        } else {
                                            self.open_saved_community_login(self.login.url.clone());
                                        }
                                    }
                                } else if let Some((notice, _)) = &self.notice {
                                    ui.label(
                                        RichText::new(notice)
                                            .size(font_size(12.0))
                                            .color(c_muted()),
                                    );
                                }
                            });
                        });
                }
                if is_voice {
                    if let Some(Target::Channel(id)) = self.current.clone() {
                        self.voice_view(ui, &name, &id);
                    }
                } else if let Some(parent) = voice_parent {
                    if ui.available_width() < 600.0 {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(&parent.name).strong());
                            if ui.button("Open voice room").clicked() {
                                self.select(Target::Channel(parent.id.clone()));
                            }
                        });
                        self.chat_view(ui, &name);
                    } else {
                        let width = (ui.available_width() * 0.5).clamp(260.0, 440.0);
                        egui::SidePanel::right("voice-text-chat")
                            .resizable(true)
                            .default_width(width)
                            .width_range(240.0..=600.0)
                            .show_inside(ui, |ui| {
                                self.chat_view(ui, &name);
                            });
                        self.voice_view(ui, &parent.name, &parent.id);
                    }
                } else {
                    self.conversation_toolbar(ui);
                    self.community_notice_bar(ui);
                    let forum = self.current.clone().and_then(|target| {
                        if let Target::Channel(id) = target {
                            self.conversation_info(&id)
                                .filter(|c| c.kind == "forum")
                                .map(|_| id)
                        } else {
                            None
                        }
                    });
                    if let Some(forum) = forum {
                        self.forum_view(ui, &forum);
                    } else {
                        self.chat_view(ui, &name);
                    }
                }
            });
    }
}
