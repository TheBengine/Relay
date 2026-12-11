//! R8.2: the channel list and user panel (the sidebar), moved unchanged out of
//! `app.rs`; only the method's visibility became `pub(super)`.
use super::*;

/// Who can join your own server, as one clickable line under its name. A
/// green dot when friends can join; the click opens Invite friends.
fn sharing_status_row(
    ui: &mut egui::Ui,
    sharing: Option<host_setup_ui::Sharing>,
) -> egui::Response {
    let (text, shared) = host_setup_ui::sharing_status(sharing);
    let font = FontId::proportional(font_size(12.0));
    let height = ui.fonts(|f| f.row_height(&font)) + 10.0;
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, format!("{text}. Invite friends"))
    });
    let response = response.on_hover_text("Invite friends");
    let palette = UI_PALETTE.with(|palette| palette.get());
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    if response.hovered() || response.has_focus() {
        painter.rect_filled(rect, 4.0, palette.hover);
    }
    let dot = Pos2::new(rect.left() + 10.0, rect.center().y);
    painter.circle_filled(dot, 4.0, if shared { c_good() } else { c_muted() });
    painter.text(
        Pos2::new(rect.left() + 20.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        font,
        if shared { c_text() } else { c_muted() },
    );
    response
}

/// Height of the sidebar's top block when the community has a banner picture.
const SERVER_BANNER_HEIGHT: f32 = 120.0;

/// The banner behind the server name: the picture cropped to fill `rect`
/// without stretching, darkened at the top so the white name stays readable.
fn paint_server_banner(ui: &egui::Ui, rect: Rect, texture: &egui::TextureHandle) {
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    painter.image(
        texture.id(),
        rect,
        cover_uv(texture.size_vec2(), rect.size()),
        Color32::WHITE,
    );
    let shade = Rect::from_min_max(
        rect.min,
        Pos2::new(rect.right(), rect.top() + rect.height().min(72.0)),
    );
    let mut mesh = egui::Mesh::default();
    let (top, bottom) = (Color32::from_black_alpha(170), Color32::TRANSPARENT);
    mesh.colored_vertex(shade.left_top(), top);
    mesh.colored_vertex(shade.right_top(), top);
    mesh.colored_vertex(shade.right_bottom(), bottom);
    mesh.colored_vertex(shade.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
}

/// Texture coordinates that make a picture of `image` size cover a `frame`:
/// the centre is kept and the overflow is cropped evenly from both sides.
fn cover_uv(image: Vec2, frame: Vec2) -> Rect {
    let full = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    if image.x <= 0.0 || image.y <= 0.0 || frame.x <= 0.0 || frame.y <= 0.0 {
        return full;
    }
    let image_ratio = image.x / image.y;
    let frame_ratio = frame.x / frame.y;
    if image_ratio > frame_ratio {
        let visible = frame_ratio / image_ratio;
        Rect::from_min_max(
            Pos2::new((1.0 - visible) / 2.0, 0.0),
            Pos2::new((1.0 + visible) / 2.0, 1.0),
        )
    } else {
        let visible = image_ratio / frame_ratio;
        Rect::from_min_max(
            Pos2::new(0.0, (1.0 - visible) / 2.0),
            Pos2::new(1.0, (1.0 + visible) / 2.0),
        )
    }
}

/// A thread or forum post as the channel list shows it.
struct SidebarThread {
    id: String,
    name: String,
    /// The channel it belongs to; empty where the server names none.
    parent: String,
    archived: bool,
    selected: bool,
    unread: u64,
    mentions: u64,
    draft: bool,
}

impl RelayApp {
    pub(super) fn conversation_has_draft(&self, target: &Target) -> bool {
        if self.current.as_ref() == Some(target) {
            !self.draft.trim().is_empty() || !self.attachments.is_empty() || self.reply.is_some()
        } else {
            self.drafts.has_draft(target)
        }
    }

    /// Whether a sidebar section ("text", "voice" or a category id) is folded
    /// away in this community.
    pub(super) fn sidebar_collapsed(&self, section: &str) -> bool {
        self.conversation_scope()
            .is_some_and(|scope| self.prefs.conversations.collapsed(&scope, section))
    }

    pub(super) fn toggle_sidebar_section(&mut self, section: &str) {
        if let Some(scope) = self.conversation_scope() {
            let collapsed = self.prefs.conversations.collapsed(&scope, section);
            self.prefs
                .conversations
                .set_collapsed(&scope, section, !collapsed);
            self.defer_preferences();
        }
    }

    /// Every thread and forum post of the community, for the channel list.
    fn sidebar_threads(&self, b: &Bootstrap) -> Vec<SidebarThread> {
        b.conversations
            .iter()
            .filter(|info| info.kind == "thread")
            .filter_map(|info| {
                let channel = b.channels.iter().find(|c| c.id == info.channel_id)?;
                let target = Target::Channel(channel.id.clone());
                let (unread, mentions) = self
                    .read_state(&target)
                    .map(|read| (read.unread_count, read.mention_count))
                    .unwrap_or_default();
                Some(SidebarThread {
                    id: channel.id.clone(),
                    name: channel.name.clone(),
                    parent: info.parent_id.clone().unwrap_or_default(),
                    archived: info.archived,
                    selected: self.current.as_ref() == Some(&target),
                    unread,
                    mentions,
                    draft: self.conversation_has_draft(&target),
                })
            })
            .collect()
    }

    fn sidebar_thread_row(&mut self, ui: &mut egui::Ui, server_id: &str, thread: &SidebarThread) {
        let name = if thread.archived {
            format!("{} · Archived", thread.name)
        } else {
            thread.name.clone()
        };
        if channel_row_glyph(
            ui,
            &name,
            channel_tooltip_identity(server_id, &thread.id),
            ChannelGlyph::Thread,
            thread.selected,
            false,
            (thread.unread, thread.mentions, thread.draft),
        )
        .clicked()
        {
            self.select(Target::Channel(thread.id.clone()));
        }
    }

    fn pending_friends_sidebar(&mut self, ui: &mut egui::Ui) {
        egui::TopBottomPanel::bottom("pending-profile-footer")
            .frame(egui::Frame::none().fill(c_card()).rounding(6.0).inner_margin(Margin::same(8.0)))
            .show_inside(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if let Some(account) = &self.central_account.account { ui.label(format!("@{}", account.handle)); }
                    if icon_button_sized(ui, 24.0, Icon::Settings, false, "User settings").clicked() { self.settings_open = true; }
                });
            });
        ui.label(RichText::new("Direct messages").strong().size(font_size(16.0)));
        ui.add_space(16.0);
        if icon_nav_row(ui, "pending-friends-nav", Icon::Users, "Friends", true).clicked() {
            self.home_page = Some(SettingsTab::Friends);
        }
        ui.add_space(16.0);
        ui.label(RichText::new("Your conversations appear here when Friends connects.").color(c_muted()));
    }

    pub(super) fn sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("channels")
            // Fluxer's wide column where the window has room for it.
            .default_width(if ctx.screen_rect().width() >= 1200.0 {
                crate::appearance::SIDEBAR_WIDTH
            } else {
                crate::appearance::SIDEBAR_WIDTH_NARROW
            })
            .width_range(180.0..=360.0)
            .resizable(true)
            // The panel colours already separate channels from chat; egui still
            // draws its resize line on hover and while dragging.
            .show_separator_line(false)
            .frame(egui::Frame::none().fill(c_panel()))
            .show(ctx, |ui| {
                ui.set_enabled(!self.modal_open());
                if self.friends_shell_pending() || (self.bootstrap.is_none() && self.central_account.account.is_some()) {
                    self.pending_friends_sidebar(ui);
                    return;
                }
                let Some(b) = self.bootstrap.clone() else {
                    return;
                };
                // A short window keeps its height for channels: the banner only
                // shows where at least 720 points are available.
                let banner = (self.selected_nav && ctx.screen_rect().height() >= 720.0)
                    .then(|| self.asset_texture("server_banner", "community"))
                    .flatten();
                // Discord's way: the name sits at the top, level with the
                // conversation header, and a banner lies behind it.
                egui::TopBottomPanel::top("server-heading")
                    .exact_height(if banner.is_some() { SERVER_BANNER_HEIGHT } else { crate::appearance::HEADER_HEIGHT })
                    .frame(egui::Frame::none())
                    .show_inside(ui, |ui| {
                        let panel = ui.max_rect();
                        if let Some(texture) = &banner {
                            paint_server_banner(ui, panel, texture);
                        }
                        let over_banner = banner.is_some();
                        let row = Rect::from_min_size(
                            panel.min + Vec2::new(16.0, (crate::appearance::HEADER_HEIGHT - 32.0) / 2.0),
                            Vec2::new((panel.width() - 32.0).max(0.0), 32.0),
                        );
                        let mut ui = ui.child_ui(row, Layout::left_to_right(Align::Center));
                        let ui = &mut ui;
                        // Left-aligned like Discord; add_sized would centre the label.
                        let heading = ui.allocate_ui_with_layout(
                            Vec2::new(ui.available_width() - 40.0, 30.0),
                            Layout::left_to_right(Align::Center),
                            |ui| ui.add(egui::Label::new(
                                RichText::new(if self.selected_nav {
                                    &b.server_name
                                } else {
                                    "Direct messages"
                                })
                                .size(font_size(16.0))
                                .family(egui::FontFamily::Name("Relay Semibold".into()))
                                .strong()
                                .color(if over_banner { Color32::WHITE } else { c_text() }),
                            )
                            .truncate(true)
                            .sense(Sense::click())),
                        )
                        .inner;
                        if self.selected_nav && heading.clicked() {
                            self.server_menu = !self.server_menu;
                        }
                        if self.selected_nav {
                            let response = if over_banner {
                                // White on the picture, whatever the theme.
                                let (rect, response) =
                                    ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
                                if response.hovered() || self.server_menu || response.has_focus() {
                                    ui.painter().rect_filled(
                                        rect,
                                        7.0,
                                        Color32::from_black_alpha(96),
                                    );
                                }
                                if response.has_focus() {
                                    ui.painter().rect_stroke(
                                        rect,
                                        7.0,
                                        Stroke::new(1.0_f32, Color32::WHITE),
                                    );
                                }
                                draw_icon(ui.painter(), rect.shrink(7.0), Icon::Chevron, Color32::WHITE);
                                response.widget_info(|| {
                                    egui::WidgetInfo::labeled(
                                        egui::WidgetType::Button,
                                        "Server options",
                                    )
                                });
                                response.on_hover_text("Server options")
                            } else {
                                icon_button(ui, Icon::Chevron, self.server_menu, "Server options")
                            };
                            self.server_menu_anchor = Pos2::new(
                                heading.rect.left() - 4.0,
                                response.rect.bottom() + 12.0,
                            );
                            if response.clicked() {
                                self.server_menu = !self.server_menu;
                            }
                        }
                    });
                if let Some(sharing) = self.own_server_sharing().filter(|_| self.selected_nav) {
                    egui::TopBottomPanel::top("sharing-status")
                        .frame(egui::Frame::none().inner_margin(Margin::symmetric(10.0, 2.0)))
                        .show_inside(ui, |ui| {
                            if sharing_status_row(ui, sharing).clicked() {
                                self.open_friend_sharing();
                            }
                        });
                }
                egui::TopBottomPanel::top("conversation-finder")
                    .frame(egui::Frame::none().inner_margin(Margin::symmetric(10.0, 6.0)))
                    .show_inside(ui, |ui| {
                        // Drawn like a search field, with the shortcut as a quiet
                        // hint on the right, so it stays one line at any text size.
                        let (rect, finder) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 30.0),
                            Sense::click(),
                        );
                        finder.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::WidgetType::Button,
                                "Find a conversation (Ctrl+K)",
                            )
                        });
                        ui.painter().rect_filled(
                            rect,
                            crate::appearance::RADIUS_MD,
                            if finder.hovered() { c_hover() } else { c_rail() },
                        );
                        let hint = ui.painter().text(
                            rect.right_center() - Vec2::new(10.0, 0.0),
                            Align2::RIGHT_CENTER,
                            "Ctrl K",
                            FontId::proportional(font_size(11.0)),
                            c_muted(),
                        );
                        let label = ui.painter().layout_no_wrap(
                            "Find a conversation".into(),
                            FontId::proportional(font_size(13.0)),
                            c_muted(),
                        );
                        if label.size().x + 30.0 < rect.width() - hint.width() {
                            ui.painter().galley(
                                Pos2::new(rect.left() + 10.0, rect.center().y - label.size().y / 2.0),
                                label,
                                c_muted(),
                            );
                        }
                        if finder.has_focus() {
                            ui.painter().rect_stroke(
                                rect,
                                crate::appearance::RADIUS_MD,
                                Stroke::new(2.0_f32, ui.visuals().hyperlink_color),
                            );
                        }
                        if finder.clicked() {
                            self.quick_switch = true;
                            self.quick_query.clear();
                            self.quick_selection = quick_switch_ui::Selection::default();
                            ui.memory_mut(|memory| {
                                memory.request_focus(egui::Id::new("quick-switch-input"))
                            });
                        }
                    });
                egui::TopBottomPanel::bottom("profile-footer")
                    .show_separator_line(false)
                    .frame(egui::Frame::none())
                    .show_inside(ui, |ui| {
                        // A floating box, as in Fluxer and Discord, that also
                        // runs under the server rail when the rail is beside
                        // this column. The panel keeps the column's own width
                        // and only reserves the box's height.
                        let slot = ui.max_rect();
                        let reach = user_box_reach(slot.left());
                        let outer = Rect::from_min_max(
                            Pos2::new(slot.left() - reach + USER_BOX_MARGIN, slot.top() + USER_BOX_MARGIN),
                            Pos2::new(slot.right() - USER_BOX_MARGIN, slot.bottom()),
                        );
                        let mut wide = ui.child_ui(outer, Layout::top_down(Align::Min));
                        let mut clip = ui.clip_rect();
                        clip.min.x = clip.min.x.min(outer.left() - 1.0);
                        wide.set_clip_rect(clip);
                        let boxed = egui::Frame::none()
                            .fill(c_card())
                            .stroke(Stroke::new(1.0_f32, c_line()))
                            .rounding(crate::appearance::RADIUS_LG)
                            .inner_margin(Margin {
                                // Puts your avatar under the middle of the rail.
                                left: if reach > 0.0 { 10.0 } else { 8.0 },
                                right: 8.0,
                                top: 10.0,
                                bottom: 10.0,
                            })
                            .show(&mut wide, |ui| {
                        ui.set_min_width(ui.max_rect().width());
                        let transfer_count = self.uploads.len() + usize::from(self.update_ui.has_transfer());
                        if transfer_count > 0 {
                            if ui
                                .add(secondary(&format!("Transfers · {transfer_count}")))
                                .clicked()
                            {
                                self.transfers_open = true;
                            }
                            ui.add_space(6.0);
                        }
                        if let Some(channel) =
                            self.voice_channel.clone().or(self.joining_voice.clone())
                        {
                            let name = b
                                .channels
                                .iter()
                                .find(|c| c.id == channel)
                                .map(|c| c.name.as_str())
                                .unwrap_or("Voice room");
                            let call = self.call_state();
                            // Discord: signal bars, "Voice Connected" in green,
                            // amber while connecting or recovering, red when paused.
                            let paused = self.voice_encryption_error.is_some();
                            let (headline, tone) = if call.reconnecting {
                                ("Reconnecting…", voice_room_ui::AMBER)
                            } else if paused {
                                ("Voice Paused", c_bad())
                            } else if self.joining_voice.is_some() {
                                ("Joining Voice…", voice_room_ui::AMBER)
                            } else if self
                                .media
                                .as_ref()
                                .is_some_and(MediaEngine::is_changing_devices)
                            {
                                ("Changing Audio Devices…", voice_room_ui::AMBER)
                            } else if self.audio_connecting && !call.ready {
                                ("Opening Audio…", voice_room_ui::AMBER)
                            } else if call.connected {
                                ("Voice Connected", c_good())
                            } else {
                                ("Connecting voice…", voice_room_ui::AMBER)
                            };
                            // Light theme: a darker amber keeps AA contrast on the light panel.
                            let tone = if tone == voice_room_ui::AMBER && c_card().r() > 128 {
                                Color32::from_rgb(138, 90, 0)
                            } else {
                                tone
                            };
                            let signal = self
                                .media
                                .as_ref()
                                .filter(|media| call.connected && media.is_active())
                                .map(|media| {
                                    crate::voice_connection::Status::from_stats(
                                        &media.network_stats(),
                                    )
                                });
                            let (level, ping) = match signal.as_ref() {
                                Some(status) => (
                                    match status.quality() {
                                        crate::connection_path::Quality::Poor => 1,
                                        crate::connection_path::Quality::Fair => 2,
                                        _ => 3,
                                    },
                                    status
                                        .rtt_ms
                                        .map(|ms| format!("Ping {ms:.0} ms"))
                                        .unwrap_or_else(|| "Ping not measured yet".into()),
                                ),
                                None if call.connected => (3, "Voice connected".to_owned()),
                                None => (0, headline.to_owned()),
                            };
                            let bars_tone = match level {
                                1 => c_bad(),
                                2 => voice_room_ui::AMBER,
                                _ => tone,
                            };
                            ui.horizontal(|ui| {
                                let text_width = (ui.available_width() - 36.0).max(80.0);
                                ui.vertical(|ui| {
                                    ui.set_width(text_width);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        let (bars, _) = ui.allocate_exact_size(
                                            Vec2::new(14.0, 12.0),
                                            Sense::hover(),
                                        );
                                        voice_room_ui::signal_bars(
                                            ui.painter(),
                                            bars,
                                            level,
                                            bars_tone,
                                        );
                                        ui.label(
                                            RichText::new(headline)
                                                .size(font_size(14.0))
                                                .family(egui::FontFamily::Name(
                                                    "Relay Semibold".into(),
                                                ))
                                                .strong()
                                                .color(tone),
                                        )
                                        .on_hover_text(ping);
                                    });
                                    let room = ui
                                        .add_sized(
                                            [text_width, 18.0],
                                            egui::Label::new(
                                                RichText::new(format!("{name} / {}", b.server_name))
                                                    .size(font_size(TEXT_CAPTION))
                                                    .color(c_muted()),
                                            )
                                            .truncate(true)
                                            .sense(Sense::click()),
                                        )
                                        .on_hover_text("Open voice room");
                                    if room.clicked() {
                                        self.select(Target::Channel(channel.clone()));
                                    }
                                    if call.connected {
                                        self.connection_path_caption(ui, text_width);
                                    }
                                    if let Some(media) = &self.media {
                                        if media.active_settings().whisper_enabled {
                                            let targets = media.whisper_targets();
                                            if !targets.is_empty() {
                                                let names: Vec<_> = targets
                                                    .iter()
                                                    .filter_map(|target| {
                                                        b.voice_members.iter().find(|member| {
                                                            &member.user.id == target
                                                        })
                                                    })
                                                    .map(|member| {
                                                        profile_ui::display_name(&member.user)
                                                            .to_owned()
                                                    })
                                                    .collect();
                                                let label = format!(
                                                    "Private to {} - F8 ({})",
                                                    names.join(", "),
                                                    if targets
                                                        .iter()
                                                        .all(|target| media.whisper_ready(target))
                                                    {
                                                        "ready"
                                                    } else {
                                                        "paused"
                                                    }
                                                );
                                                ui.add_sized(
                                                    [text_width, 18.0],
                                                    egui::Label::new(
                                                        RichText::new(&label)
                                                            .size(font_size(TEXT_CAPTION))
                                                            .color(c_accent()),
                                                    )
                                                    .truncate(true),
                                                )
                                                .on_hover_text(label);
                                            }
                                        }
                                    }
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if icon_button(
                                        ui,
                                        Icon::HangUp,
                                        false,
                                        if call.ready {
                                            "Disconnect"
                                        } else {
                                            "Cancel voice join"
                                        },
                                    )
                                    .clicked()
                                    {
                                        self.leave_voice();
                                    }
                                });
                            });
                            // Discord's row under "Voice Connected": camera and screen
                            // share are always one click away, lit while they run.
                            ui.add_space(4.0);
                            let ready = call.ready;
                            let mut toggle = None;
                            ui.columns(2, |columns| {
                                for (column, camera) in columns.iter_mut().zip([true, false]) {
                                    let starting = self.source_starting(camera);
                                    let live = if camera { call.camera_live } else { call.screen_live };
                                    let active = live || starting;
                                    let label = match (camera, active) {
                                        (true, false) => "Turn on camera",
                                        (true, true) if starting => "Opening camera…",
                                        (true, true) => "Turn off camera",
                                        (false, false) => "Share your screen",
                                        (false, true) if starting => "Opening source…",
                                        (false, true) => "Stop sharing",
                                    };
                                    let enabled = ready || active;
                                    let (rect, response) = column.allocate_exact_size(
                                        Vec2::new(column.available_width(), 32.0),
                                        if enabled { Sense::click() } else { Sense::hover() },
                                    );
                                    // Discord: a running camera or share turns the button white.
                                    let fill = if active {
                                        c_text()
                                    } else if response.hovered() && enabled {
                                        c_text().gamma_multiply(0.18)
                                    } else {
                                        c_hover()
                                    };
                                    column.painter().rect_filled(rect, 6.0, fill);
                                    if response.has_focus() {
                                        column.painter().rect_stroke(rect, 6.0, Stroke::new(2.0_f32, c_accent()));
                                    }
                                    draw_icon(
                                        column.painter(),
                                        egui::Rect::from_center_size(rect.center(), Vec2::splat(18.0)),
                                        if camera { Icon::Camera } else { Icon::Screen },
                                        if active {
                                            c_card()
                                        } else if enabled {
                                            c_text()
                                        } else {
                                            c_muted()
                                        },
                                    );
                                    response.widget_info(|| {
                                        egui::WidgetInfo::labeled(egui::WidgetType::Button, label)
                                    });
                                    let response = if enabled {
                                        response.on_hover_text(label)
                                    } else {
                                        response.on_hover_text("Available once voice is connected")
                                    };
                                    if enabled && response.clicked() {
                                        toggle = Some(camera);
                                    }
                                }
                            });
                            match toggle {
                                Some(true) => self.camera_toggle(),
                                Some(false) => self.screen_toggle(),
                                None => {}
                            }
                            ui.add_space(6.0);
                            ui.separator();
                            ui.add_space(6.0);
                        }
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            self.self_profile_button(ui, &b.user);
                            if icon_button_sized(
                                ui,
                                24.0,
                                Icon::Mic,
                                self.muted,
                                if self.muted {
                                    "Unmute microphone"
                                } else {
                                    "Mute microphone"
                                },
                            )
                            .clicked()
                            {
                                self.toggle_mute();
                            }
                            self.audio_device_menu(ui, true);
                            if icon_button_sized(
                                ui,
                                24.0,
                                Icon::Headphones,
                                self.deafened,
                                if self.deafened { "Undeafen" } else { "Deafen" },
                            )
                            .clicked()
                            {
                                self.toggle_deafen();
                            }
                            self.audio_device_menu(ui, false);
                            if icon_button_sized(ui, 24.0, Icon::Settings, false, "User settings")
                                .clicked()
                            {
                                self.settings_open = true;
                            }
                        });
                            });
                        let boxed = boxed.response.rect;
                        ui.allocate_rect(
                            Rect::from_min_max(
                                slot.min,
                                Pos2::new(slot.right(), boxed.bottom() + USER_BOX_MARGIN),
                            ),
                            Sense::hover(),
                        );
                        if reach > 0.0 {
                            note_user_box_top(ui.ctx(), boxed.top() - USER_BOX_MARGIN);
                        }
                    });
                egui::ScrollArea::vertical()
                    .id_source("channel-navigation")
                    .show(ui, |ui| {
                        if self.selected_nav {
                            // Rows bring their own one-point gap, so the list
                            // keeps a 34-point pitch like Discord's.
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.add_space(crate::appearance::SPACE_2);
                            if icon_nav_row(
                                ui,
                                "server-events",
                                Icon::Calendar,
                                "Events",
                                self.home_page == Some(SettingsTab::Events),
                            )
                            .clicked()
                            {
                                self.home_page = Some(SettingsTab::Events);
                            }
                            let can_create = b.has_permission(PERMISSION_CHANNELS);
                            // Threads and forum posts hang under their channel;
                            // the ones not shown there end up in a last section.
                            let mut threads = self.sidebar_threads(&b);
                            for kind in ["text", "voice"] {
                                ui.add_space(crate::appearance::SPACE_4);
                                let folded = self.sidebar_collapsed(kind);
                                let header = section_header(
                                    ui,
                                    ("channel-section", kind),
                                    if kind == "text" {
                                        "TEXT CHANNELS"
                                    } else {
                                        "VOICE CHANNELS"
                                    },
                                    folded,
                                    Sense::click(),
                                    if can_create { 34.0 } else { 0.0 },
                                );
                                if header.clicked() {
                                    self.toggle_sidebar_section(kind);
                                }
                                if can_create {
                                    // Its right edge lines up with the rows below.
                                    let plus = Rect::from_center_size(
                                        Pos2::new(header.rect.right() + 13.0, header.rect.center().y),
                                        Vec2::splat(22.0),
                                    );
                                    if icon_button_at(
                                        ui,
                                        plus,
                                        header.id.with("create"),
                                        Icon::Plus,
                                        "Create channel",
                                    )
                                    .clicked()
                                    {
                                        self.channel_kind =
                                            if kind == "voice" { "voice" } else { "text" };
                                        self.create_channel_open = true;
                                    }
                                }
                                ui.add_space(2.0);
                                let mut last_category: Option<Option<String>> = None;
                                let mut category_folded = false;
                                let mut channels: Vec<_> = b
                                    .channels
                                    .iter()
                                    .filter(|channel| {
                                        channel.kind == kind
                                            && self.community_channel(channel)
                                            && !self.channel_hidden_by_server_policy(channel)
                                    })
                                    .collect();
                                channels.sort_by_key(|channel| {
                                    (
                                        channel
                                            .category_id
                                            .as_deref()
                                            .and_then(|id| {
                                                self.admin_data
                                                    .get("categories")
                                                    .and_then(serde_json::Value::as_array)
                                                    .and_then(|categories| {
                                                        categories.iter().find(|category| {
                                                            category["id"].as_str() == Some(id)
                                                        })
                                                    })
                                                    .and_then(|category| {
                                                        category["position"].as_i64()
                                                    })
                                            })
                                            .unwrap_or(i64::MIN),
                                        channel.category_id.clone(),
                                        channel.position,
                                    )
                                });
                                for channel in channels {
                                    if last_category.as_ref() != Some(&channel.category_id) {
                                        category_folded = false;
                                        if let Some(id) = &channel.category_id {
                                            category_folded = self.sidebar_collapsed(id);
                                            if !folded {
                                                let category = self
                                                    .admin_data
                                                    .get("categories")
                                                    .and_then(serde_json::Value::as_array)
                                                    .and_then(|categories| {
                                                        categories.iter().find(|category| {
                                                            category["id"].as_str() == Some(id)
                                                        })
                                                    })
                                                    .and_then(|category| category["name"].as_str())
                                                    .unwrap_or("Category")
                                                    .to_owned();
                                                ui.add_space(crate::appearance::SPACE_2);
                                                self.category_interactions(
                                                    ui,
                                                    id,
                                                    &category,
                                                    category_folded,
                                                );
                                            }
                                        }
                                        last_category = Some(channel.category_id.clone());
                                    }
                                    let unread = self
                                        .read_state(&Target::Channel(channel.id.clone()))
                                        .map(|read| (read.unread_count, read.mention_count))
                                        .unwrap_or_default();
                                    let chat = (kind == "voice")
                                        .then(|| {
                                            b.channels.iter().find(|chat| {
                                                chat.voice_parent_id.as_ref() == Some(&channel.id)
                                            })
                                        })
                                        .flatten();
                                    let selected = self.current.as_ref()
                                        == Some(&Target::Channel(channel.id.clone()));
                                    let chat_selected = chat.is_some_and(|chat| {
                                        self.current.as_ref()
                                            == Some(&Target::Channel(chat.id.clone()))
                                    });
                                    let occupied = kind == "voice"
                                        && (self.voice_channel.as_ref() == Some(&channel.id)
                                            || self.joining_voice.as_ref() == Some(&channel.id)
                                            || b.voice_members
                                                .iter()
                                                .any(|member| member.channel_id == channel.id));
                                    let conversation_kind = self
                                        .conversation_info(&channel.id)
                                        .map(|info| info.kind.clone());
                                    // Posts of a forum are listed in the forum itself.
                                    let forum = conversation_kind.as_deref() == Some("forum");
                                    let hidden = folded || category_folded;
                                    let (nested, rest): (Vec<_>, Vec<_>) =
                                        std::mem::take(&mut threads).into_iter().partition(|thread| {
                                            thread.parent == channel.id
                                                && (thread.selected
                                                    || thread.unread > 0
                                                    || (!hidden && !forum && !thread.archived))
                                        });
                                    threads = rest;
                                    // A folded section still shows where you are,
                                    // what is new and where people are talking.
                                    if hidden
                                        && !(selected
                                            || chat_selected
                                            || unread.0 > 0
                                            || occupied
                                            || !nested.is_empty())
                                    {
                                        continue;
                                    }
                                    let draft_target = match chat {
                                        Some(chat) => Some(Target::Channel(chat.id.clone())),
                                        None if kind == "voice" => None,
                                        None => Some(Target::Channel(channel.id.clone())),
                                    };
                                    let draft = draft_target
                                        .as_ref()
                                        .is_some_and(|target| self.conversation_has_draft(target));
                                    let channel_response = channel_row_glyph(
                                        ui,
                                        &channel.name,
                                        channel_tooltip_identity(&b.server_id, &channel.id),
                                        ChannelGlyph::of(
                                            kind == "voice",
                                            conversation_kind.as_deref(),
                                        ),
                                        selected,
                                        self.voice_channel.as_ref() == Some(&channel.id),
                                        (unread.0, unread.1, draft),
                                    );
                                    self.channel_interactions(ui, channel, &channel_response);
                                    let chat_clicked = chat.is_some_and(|_| {
                                        desktop_ui::voice_chat_action(
                                            ui,
                                            &channel_response,
                                            chat_selected,
                                        )
                                        .clicked()
                                    });
                                    if chat_clicked {
                                        if let Some(chat) = chat {
                                            self.select(Target::Channel(chat.id.clone()));
                                        }
                                    } else if channel_response.clicked() {
                                        self.select(Target::Channel(channel.id.clone()));
                                        if kind == "voice" {
                                            self.join_voice(channel.id.clone());
                                        }
                                    }
                                    for thread in &nested {
                                        self.sidebar_thread_row(ui, &b.server_id, thread);
                                    }
                                    if kind == "voice" {
                                        for member in b
                                            .voice_members
                                            .iter()
                                            .filter(|m| m.channel_id == channel.id)
                                        {
                                            ui.add_space(3.0);
                                            ui.horizontal(|ui| {
                                                ui.add_space(38.0);
                                                self.user_avatar(
                                                    ui,
                                                    &member.user,
                                                    22.0,
                                                    self.member_speaking(member),
                                                );
                                                let name_width = (ui.available_width()
                                                    - if member.muted || member.deafened {
                                                        22.0
                                                    } else {
                                                        0.0
                                                    })
                                                .max(20.0);
                                                // Left-aligned beside the avatar; `add_sized`
                                                // would centre the name in the remaining width.
                                                ui.allocate_ui_with_layout(
                                                    Vec2::new(name_width, 22.0),
                                                    Layout::left_to_right(Align::Center),
                                                    |ui| {
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new(
                                                                    profile_ui::display_name(
                                                                        &member.user,
                                                                    ),
                                                                )
                                                                .size(font_size(13.0))
                                                                .color(c_muted()),
                                                            )
                                                            .truncate(true),
                                                        )
                                                        .on_hover_text(&member.user.username);
                                                    },
                                                );
                                                if member.muted || member.deafened {
                                                    icon(
                                                        ui,
                                                        if member.deafened {
                                                            Icon::Headphones
                                                        } else {
                                                            Icon::Mic
                                                        },
                                                        14.0,
                                                        c_muted(),
                                                    );
                                                }
                                            });
                                            ui.add_space(3.0);
                                        }
                                    }
                                }
                            }
                            if !threads.is_empty() {
                                // Folded until asked for: archived threads, read
                                // forum posts and threads of channels not listed.
                                ui.add_space(crate::appearance::SPACE_4);
                                let open = self.sidebar_collapsed("other-threads-open");
                                if section_header(
                                    ui,
                                    "other-threads",
                                    "OTHER THREADS & POSTS",
                                    !open,
                                    Sense::click(),
                                    0.0,
                                )
                                .clicked()
                                {
                                    self.toggle_sidebar_section("other-threads-open");
                                }
                                ui.add_space(2.0);
                                for thread in &threads {
                                    if open || thread.selected || thread.unread > 0 {
                                        self.sidebar_thread_row(ui, &b.server_id, thread);
                                    }
                                }
                            }
                            ui.add_space(crate::appearance::SPACE_3);
                        } else {
                            ui.add_space(crate::appearance::SPACE_2);
                            self.groups_navigation(ui);
                            let recent = self
                                .conversation_scope()
                                .map(|scope| self.prefs.conversations.recent_directs(&scope))
                                .unwrap_or_default();
                            let query = self.people_search.to_lowercase();
                            let mut people: Vec<_> = b
                                .members
                                .iter()
                                .filter(|member| {
                                    member.id != b.user.id
                                        && (!self.in_people()
                                            || b.social.friends.contains(&member.id))
                                        && (member.username.to_lowercase().contains(&query)
                                            || profile_ui::display_name(member)
                                                .to_lowercase()
                                                .contains(&query))
                                })
                                .collect();
                            people.sort_by_key(|member| {
                                recent
                                    .iter()
                                    .position(|target| target == &Target::Direct(member.id.clone()))
                                    .unwrap_or(usize::MAX)
                            });
                            egui::Frame::none()
                                .inner_margin(Margin::symmetric(SIDEBAR_ROW_INSET, 0.0))
                                .show(ui, |ui| {
                                    for member in people {
                                        let (unread, mentions) = self
                                            .read_state(&Target::Direct(member.id.clone()))
                                            .map(|read| (read.unread_count, read.mention_count))
                                            .unwrap_or_default();
                                        let texture = self.avatar_texture(member);
                                        let response = user_row(
                                            ui,
                                            member,
                                            self.current.as_ref()
                                                == Some(&Target::Direct(member.id.clone())),
                                            unread,
                                            mentions,
                                            self.conversation_has_draft(&Target::Direct(member.id.clone())),
                                            texture.as_ref(),
                                        );
                                        self.paint_presence_badge(ui, &member.id, &response);
                                        self.user_interactions(ui, member, &response);
                                        if response.clicked() {
                                            self.select(Target::Direct(member.id.clone()));
                                        }
                                    }
                                });
                            if b.members.len() <= 1 {
                                ui.add_space(10.0);
                                ui.label(
                                    RichText::new("Invite someone to start a conversation.")
                                        .size(font_size(13.0))
                                        .color(c_muted()),
                                );
                            }
                        }
                    });
            });
    }
}

#[cfg(test)]
mod banner_tests {
    use super::*;

    #[test]
    fn banner_fills_its_frame_by_cropping_instead_of_stretching() {
        let frame = Vec2::new(240.0, 120.0);
        // Same shape: the whole picture.
        let same = cover_uv(Vec2::new(480.0, 240.0), frame);
        assert!((same.width() - 1.0).abs() < 1e-6 && (same.height() - 1.0).abs() < 1e-6);
        // Wider picture: full height, sides cropped evenly.
        let wide = cover_uv(Vec2::new(960.0, 240.0), frame);
        assert!((wide.height() - 1.0).abs() < 1e-6);
        assert!((wide.width() - 0.5).abs() < 1e-6);
        assert!((wide.center().x - 0.5).abs() < 1e-6);
        // Taller picture: full width, top and bottom cropped evenly.
        let tall = cover_uv(Vec2::new(240.0, 480.0), frame);
        assert!((tall.width() - 1.0).abs() < 1e-6);
        assert!((tall.height() - 0.25).abs() < 1e-6);
        assert!((tall.center().y - 0.5).abs() < 1e-6);
        // The shown part always has the frame's shape.
        for image in [Vec2::new(960.0, 240.0), Vec2::new(240.0, 480.0), Vec2::new(300.0, 100.0)] {
            let uv = cover_uv(image, frame);
            let shown = Vec2::new(uv.width() * image.x, uv.height() * image.y);
            assert!((shown.x / shown.y - frame.x / frame.y).abs() < 1e-4, "{image:?}");
        }
        // Nothing to divide by: fall back to the whole picture.
        let empty = cover_uv(Vec2::ZERO, frame);
        assert_eq!(empty, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)));
    }
}

#[cfg(test)]
mod draft_sidebar_tests {
    use super::*;

    fn text_bounds(shape: &egui::Shape, label: &str, found: &mut Vec<Rect>) {
        match shape {
            egui::Shape::Text(text) if text.galley.job.text == label => {
                found.push(Rect::from_min_size(text.pos, text.galley.size()));
            }
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    text_bounds(shape, label, found);
                }
            }
            _ => {}
        }
    }

    #[test]
    fn channel_and_direct_draft_labels_preserve_unread_badges_and_accessible_names() {
        for width in [180.0, 240.0] {
            for scale in [1.0, 1.4] {
                let ctx = egui::Context::default();
                ctx.enable_accesskit();
                let old_scale = UI_FONT_SCALE.with(|value| value.replace(scale));
                let user = User {
                    username: "Mira".into(),
                    ..Default::default()
                };
                let mut rows = Vec::new();
                let output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 300.0))),
                        ..Default::default()
                    },
                    |ctx| {
                        egui::SidePanel::left("draft-test")
                            .exact_width(width)
                            .show(ctx, |ui| {
                                rows.push(
                                    channel_row(
                                        ui,
                                        "general",
                                        egui::Id::new("draft-channel"),
                                        false,
                                        false,
                                        false,
                                        (120, 120, true),
                                    )
                                    .rect,
                                );
                                rows.push(user_row(ui, &user, false, 120, 120, true, None).rect);
                            });
                    },
                );
                UI_FONT_SCALE.with(|value| value.set(old_scale));
                let mut drafts = Vec::new();
                let mut unread = Vec::new();
                for shape in &output.shapes {
                    text_bounds(&shape.shape, "Draft", &mut drafts);
                    text_bounds(&shape.shape, "99+", &mut unread);
                }
                assert_eq!(drafts.len(), 2);
                assert_eq!(unread.len(), 2);
                for ((draft, unread), row) in drafts.iter().zip(&unread).zip(&rows) {
                    assert!(row.contains_rect(*draft));
                    assert!(row.contains_rect(*unread));
                    assert!(
                        draft.right() < unread.left(),
                        "Draft must not cover unread count"
                    );
                }
                let nodes = output.platform_output.accesskit_update.unwrap().nodes;
                assert!(nodes
                    .iter()
                    .any(|(_, node)| node.name() == Some("general, draft")));
                assert!(nodes
                    .iter()
                    .any(|(_, node)| node.name() == Some("Mira, draft")));
            }
        }
    }
}
