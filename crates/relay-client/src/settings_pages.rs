//! Floating desktop settings with grouped navigation and real native controls.
use super::*;
use crate::audio_settings::LatencyMode;
use crate::settings_ui as controls;

fn settings_close_rect(viewport: Rect) -> Rect {
    Rect::from_min_size(Pos2::new(viewport.right() - 52.0, viewport.top() + 18.0), Vec2::new(40.0, 62.0))
}

// Keep every live state on the same three rows: changing meter values must
// never reflow the settings beneath them.
fn sensitivity_readout(ui: &mut egui::Ui, level_db: f32, open_db: Option<f32>,
    live: bool, muted: bool, transmitting: bool) {
    use crate::self_listen::METER_FLOOR_DB;
    let close_offset_db = 20.0 * crate::voice_gate::CLOSE_RATIO.log10();
    ui.vertical(|ui| {
        let level_text = if !live {
            "not measured".to_owned()
        } else if level_db <= METER_FLOOR_DB {
            "silent".to_owned()
        } else {
            format!("{level_db:.0} dB")
        };
        ui.add(egui::Label::new(RichText::new(format!("Level: {level_text}")).color(c_muted())).truncate(true));
        if let Some(open_db) = open_db {
            ui.add(egui::Label::new(
                RichText::new(format!(
                    "Opens at {open_db:.0} dB · closes at {:.0} dB",
                    open_db + close_offset_db
                ))
                .color(c_muted()),
            ).truncate(true));
        } else {
            ui.add(egui::Label::new(RichText::new("Waiting for the automatic threshold").color(c_muted())).truncate(true));
        }
        if live {
            let (text, color) = if muted {
                ("· muted", c_bad())
            } else if transmitting {
                ("· transmitting", c_good())
            } else {
                ("· not transmitting", c_muted())
            };
            ui.add(egui::Label::new(RichText::new(text).color(color)).truncate(true));
        } else {
            ui.add(egui::Label::new(RichText::new("· microphone not active").color(c_muted())).truncate(true));
        }
    });
}

fn voice_delay_counter(
    ui: &mut egui::Ui,
    audio: &AudioSettings,
    applied: &AudioSettings,
    period_ms: Option<f32>,
) {
    let budget = audio.voice_delay_budget_for_output(period_ms);
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Expected voice delay").strong());
        ui.label(RichText::new(budget.label()).size(font_size(18.0)).color(c_accent()));
        help_tip(ui, "expected voice delay", "A conservative settings budget, assuming the sender and receiver use these settings. It is not a measured end-to-end delay. Network, devices and runtime processing add more time; the receive buffer may start playback sooner than its target.");
        ui.label(
            RichText::new("Settings budget · network and devices add more")
                .size(font_size(crate::appearance::TEXT_CAPTION))
                .color(c_muted()),
        );
    });
    if audio != applied {
        controls::description(
            ui,
            &format!(
                "Preview · applied budget: {}. Save changes applies your choices.",
                applied.voice_delay_budget_for_output(period_ms).label()
            ),
        );
    }
}

fn voice_delay_details(ui: &mut egui::Ui, audio: &AudioSettings, period_ms: Option<f32>) {
    let budget = audio.voice_delay_budget_for_output(period_ms);
    egui::CollapsingHeader::new("What affects this delay?")
        .id_source("voice-delay-details")
        .show(ui, |ui| {
            ui.label(format!("Packet collection: {} ms · processing batch: {} ms", audio.packet_duration_ms(), budget.capture_ms));
            controls::description(ui, "Packet collection is counted once. Noise suppression or echo cancellation requires at least a 10 ms processing batch, even with 5 ms packets.");
            ui.label(format!("Noise suppression lookahead: {} ms", budget.suppression_ms));
            ui.label(format!("Speech-start history: {} ms", budget.speech_start_ms));
            ui.label(budget.codec_ms.map(|ms| format!("Voice codec lookahead: {ms:.1} ms")).unwrap_or_else(|| "Voice codec lookahead: unavailable".into()));
            ui.label(if audio.adaptive_jitter {
                format!("Receive buffer target: {}–{} ms · automatic", budget.receive_min_ms, budget.receive_max_ms)
            } else {
                format!("Receive buffer target: {} ms · fixed", budget.receive_min_ms)
            });
            ui.label(format!("Playback timing reserve: {:.1} ms", budget.playback_ms));
            if audio.clean_incoming {
                ui.label(format!("Cleaning up what you hear: {:.1} ms", budget.incoming_cleanup_ms));
            }
            controls::description(ui, "This combines your outgoing processing with your incoming buffer to compare settings. A real call uses the sender's processing and the listener's buffer; other people may choose different settings.");
            controls::description(ui, "Bitrate changes quality and bandwidth, not a fixed delay. Gain, volume, sounds, overlay, ducking and priority do not add a configured voice buffer.");
            controls::description(ui, "Voice activity threshold decides when speech starts sending. Speech-start history preserves the preceding 10 ms (20 ms with 20 ms packets), adding up to that much to a new talkspurt. A strictly silent lead-in can be skipped when the next packet is already queued; quiet word beginnings are retained. The full history is included in this conservative budget and never used for push-to-talk. Hold keeps sending after speech stops; it is not added to each packet. Push-to-talk adds key detection time.");
            controls::description(ui, "Echo delay aligns the speaker reference; its slider value is not an extra transmission delay. Device format conversion and buffers, connection quality, TCP fallback, CPU load and video/screen sharing can change real delay and are not predictable from these settings.");
        });
}

fn bluetooth_hint(
    ui: &mut egui::Ui,
    devices: &crate::audio_settings::AudioDevices,
    audio: &AudioSettings,
) {
    if audio
        .input_device
        .as_ref()
        .or(devices.default_input.as_ref())
        .into_iter()
        .chain(
            audio
                .output_device
                .as_ref()
                .or(devices.default_output.as_ref()),
        )
        .any(|name| devices.bluetooth.contains(name))
    {
        controls::description(ui, "Bluetooth can add substantial audio delay. A wired or USB headset usually has lower latency.");
    }
}

/// Processed level in dBFS with the recommended speech zone, the manual
/// voice-activation threshold, and the numbers as text (never colour alone).
pub(super) fn microphone_meter(ui: &mut egui::Ui, reading: crate::self_listen::Reading, threshold_db: Option<f32>, muted: bool) {
    use crate::self_listen::{meter_fraction, LOUD_DB, METER_FLOOR_DB, QUIET_DB};
    let width = ui.available_width().max(160.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 24.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    let x = |db: f32| rect.left() + rect.width() * meter_fraction(db);
    painter.rect_filled(rect, 4.0, c_card());
    let zone = egui::Rect::from_x_y_ranges(x(QUIET_DB)..=x(LOUD_DB), rect.y_range());
    painter.rect_filled(zone, 0.0, c_good().gamma_multiply(0.18));
    let fill = egui::Rect::from_min_max(rect.min, egui::pos2(x(reading.level_db), rect.bottom()));
    let color = if reading.level_db > LOUD_DB {
        c_bad()
    } else if reading.level_db >= QUIET_DB {
        c_good()
    } else {
        c_accent()
    };
    painter.rect_filled(fill.shrink2(egui::vec2(0.0, 5.0)), 2.0, color);
    if let Some(threshold) = threshold_db {
        let tx = x(threshold);
        painter.line_segment([egui::pos2(tx, rect.top()), egui::pos2(tx, rect.bottom())], egui::Stroke::new(2.0_f32, c_text()));
    }
    painter.rect_stroke(rect, 4.0, egui::Stroke::new(1.0_f32, c_line()));
    let level = if reading.level_db <= METER_FLOOR_DB {
        "silent".to_owned()
    } else {
        format!("{:.0} dB", reading.level_db)
    };
    response.on_hover_text(format!("Level {level}. Speech zone {QUIET_DB:.0} to {LOUD_DB:.0} dB."));
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(format!("Level: {level}")).color(c_muted()));
        ui.label(RichText::new(format!("· speech zone {QUIET_DB:.0} to {LOUD_DB:.0} dB")).color(c_muted()));
        if let Some(threshold) = threshold_db {
            ui.label(RichText::new(format!("· activation marker {threshold:.0} dB")).color(c_muted()));
        }
        let (text, color) = if muted {
            ("· you are muted, so others would not hear you", c_bad())
        } else if reading.gate_open {
            ("· others would hear you now", c_good())
        } else {
            ("· not transmitting", c_muted())
        };
        ui.label(RichText::new(text).color(color));
    });
}

fn page_scroll(id: impl std::hash::Hash, capture_bottom: bool) -> egui::ScrollArea {
    egui::ScrollArea::vertical()
        .id_source(id)
        .auto_shrink([false, false])
        .animated(false)
        .stick_to_bottom(capture_bottom)
}

impl SettingsTab {
    fn label(self) -> &'static str {
        use crate::i18n::tr;
        match self {
            Self::Account => tr("settings-nav-account"),
            Self::Profiles => tr("settings-nav-profiles"),
            Self::Friends => tr("settings-nav-friends"),
            Self::Events => tr("settings-nav-events"),
            Self::Mentions => tr("settings-nav-inbox"),
            Self::Encryption => tr("settings-nav-encryption"),
            Self::Privacy => tr("settings-nav-privacy"),
            Self::Connections => tr("settings-nav-connections"),
            Self::VoiceVideo => tr("settings-nav-voice-video"),
            Self::Appearance => tr("settings-nav-appearance"),
            Self::Accessibility => tr("settings-nav-accessibility"),
            Self::Notifications => tr("settings-nav-notifications"),
            Self::Sounds => tr("settings-nav-sounds"),
            Self::Keybinds => tr("settings-nav-keybinds"),
            Self::Advanced => tr("settings-nav-advanced"),
            Self::Server => tr("settings-nav-server"),
            Self::Help => tr("settings-nav-help"),
            Self::Language => tr("settings-nav-language"),
            Self::StreamerMode => tr("settings-nav-streamer"),
        }
    }
    fn matches(self, query: &str) -> bool {
        let words = match self {
            Self::Account => "account password sessions devices username logout authenticator two factor security recovery shared global unique browser",
            Self::Profiles => "profiles avatar account picture display name bio about me pronouns accent banner colors identity effects animation speed amount",
            Self::Friends => "friends requests block blocked status online idle invisible do not disturb",
            Self::Events => "events scheduled interested calendar upcoming",
            Self::Mentions => "inbox mentions unread notifications",
            Self::Encryption => "encryption security devices fingerprint verify keys trust history backup recovery transfer new pc computer",
            Self::Privacy => "privacy safety remembered login drafts credentials vault",
            Self::Connections => "connections communities servers address invitation method automatic tailscale iroh direct route",
            Self::VoiceVideo => "voice video microphone input output volume camera screen noise echo buffer bitrate debugging troubleshooting delay latency overlay whisper priority gaming bandwidth codec encoder gateway",
            Self::Appearance => "appearance theme dark light onyx ash font zoom compact cozy messages spacing emoji suggestions convert send chat box composer",
            Self::Accessibility => "accessibility motion animation gifs text readability",
            Self::Notifications => "notifications mentions alerts desktop previews mute community channel",
            Self::Sounds => "sounds audio notifications ring ringtone ringback call message mute unmute deafen undeafen join leave volume custom wav",
            Self::Keybinds => "keybinds keyboard shortcuts push talk hotkey mute deafen overlay squad whisper",
            Self::Advanced => "advanced updates download automatic startup windows storage data location folder drive move preferences reset version connection close quit window tray background hidden icons lan party profile low latency gif giphy offline licenses",
            Self::Server => "server community roles channels permissions members invitations backups hosting access check effective",
            Self::Help => "help start invite join friends encryption verify devices keyboard shortcuts status connection health live check support report diagnostics recovery missing history new device",
            Self::Language => "language languages translation danish dansk english sprog spellcheck spelling stavekontrol dictionary ordbog",
            Self::StreamerMode => "streamer streaming stream mode obs twitch hide privacy addresses invitations notifications",
        };
        // Searching in the interface language finds the page by its own name too.
        let label = self.label().to_lowercase();
        query
            .split_whitespace()
            .all(|word| words.contains(word) || label.contains(word))
    }
}

impl RelayApp {
    pub(super) fn update_appearance(&mut self, ctx: &egui::Context, system: Option<eframe::Theme>) {
        let changed =
            self.applied_appearance != self.prefs.appearance || self.applied_system_theme != system;
        if changed {
            self.prefs.appearance = self.prefs.appearance.clone().normalized();
            let colors = self.prefs.appearance.apply(ctx, system);
            UI_PALETTE.with(|palette| palette.set(colors));
            UI_FONT_SCALE.with(|scale| scale.set(self.prefs.appearance.font_scale));
            self.applied_appearance = self.prefs.appearance.clone();
            self.applied_system_theme = system;
            self.row_heights = RowHeights::default();
            ctx.request_repaint();
        }
    }

    pub(super) fn close_settings(&mut self) {
        self.settings_open = false;
        self.cameras_page_seen = false;
        self.stop_source_preview();
        self.stop_settings_mic_test();
        // An unsaved gate draft was heard live in the call; the call keeps the saved one.
        if let Some(media) = &self.media {
            media.preview_gate(&self.audio_applied);
        }
        self.defer_preferences();
    }

    fn stop_settings_mic_test(&mut self) {
        if self.mic_test {
            if let Some(media) = &mut self.media {
                media.stop_microphone_test();
            }
            self.mic_test = false;
        }
        self.mic_meter = None;
    }

    /// Hear the edited draft in the running preview without saving it.
    pub(super) fn sync_microphone_preview(&mut self) {
        if !self.mic_test {
            return;
        }
        // An unplugged chosen device previews on the Windows default meanwhile.
        let draft = self.effective_audio(&self.prefs.audio);
        let Some(media) = &mut self.media else { return };
        match media.update_microphone_preview(&draft) {
            Ok(crate::self_listen::PreviewChange::Reopen) => {
                self.mic_meter = Some(crate::self_listen::LevelAnalyzer::new(Instant::now()));
                self.notice = Some(("Reopening the preview with your new device…".into(), Instant::now()));
            }
            Ok(_) => {}
            Err(error) => {
                self.mic_test = false;
                self.mic_meter = None;
                self.error = Some(format!("Microphone preview: {error}"));
            }
        }
    }

    pub(super) fn settings_view(&mut self, ctx: &egui::Context) {
        let audio_before = self.prefs.audio.clone();
        let on_voice_video = self.settings_tab == SettingsTab::VoiceVideo;
        if on_voice_video && !self.inventory_loaded && self.inventory_rx.is_none() {
            self.refresh_devices();
        } else if on_voice_video && !self.cameras_page_seen {
            // Opening the page shows cameras plugged in since the last list.
            self.refresh_cameras();
        }
        self.cameras_page_seen = on_voice_video;
        let before = (
            self.compact,
            self.ui_scale,
            self.prefs.notifications,
            self.prefs.notification_previews,
            self.prefs.mentions_only,
            self.prefs.remember_drafts,
            self.prefs.remember_session,
            self.prefs.reduced_motion,
            self.prefs.ptt_key,
            self.prefs.appearance.clone(),
            self.prefs.screen_options,
            self.prefs.camera_options,
        );
        let screen = ctx.screen_rect();
        let rect = Rect::from_min_max(
            Pos2::new(screen.left(), (screen.top() + 32.0).min(screen.bottom())),
            screen.max,
        );
        let size = rect.size();
        let nav_width = (size.x * 0.23).clamp(174.0, 232.0);
        egui::Window::new("Settings")
            .id(egui::Id::new("desktop-settings-window"))
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .movable(false)
            .constrain(false)
            .fixed_rect(rect)
            .frame(egui::Frame::none().fill(c_bg()))
            .show(ctx, |ui| {
                ui.set_min_size(size);
                ui.set_max_size(size);
                egui::SidePanel::left("settings-navigation")
                    .exact_width(nav_width)
                    .resizable(false)
                    .frame(egui::Frame::none().fill(c_panel()))
                    .show_inside(ui, |ui| {
                        ui.style_mut().spacing.scroll = egui::style::ScrollStyle::solid();
                        egui::Frame::none()
                            .inner_margin(Margin {
                                left: 16.0,
                                right: 12.0,
                                top: 20.0,
                                bottom: 20.0,
                            })
                            .show(ui, |ui| {
                                let search = if self.settings_tab == SettingsTab::Server {
                                    &mut self.admin_ui.search
                                } else {
                                    &mut self.settings_search
                                };
                                ui.add_sized(
                                    [ui.available_width(), 32.0],
                                    egui::TextEdit::singleline(&mut *search)
                                        .hint_text(crate::app::hint(crate::i18n::tr("settings-search")))
                                        .margin(Vec2::new(8.0, 7.0)),
                                );
                                ui.add_space(16.0);
                                let query = search.to_lowercase();
                                egui::ScrollArea::vertical()
                                    .id_source("settings-navigation-scroll")
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        if self.settings_tab == SettingsTab::Server {
                                            if let Some(bootstrap) = self.bootstrap.as_ref() {
                                                self.admin_ui.navigation(ui, bootstrap, &query);
                                            }
                                            controls::divider(ui);
                                            if controls::nav_item(
                                                ui,
                                                "return-user-settings",
                                                crate::i18n::tr("settings-back-to-user"),
                                                false,
                                            )
                                            .clicked()
                                            {
                                                self.settings_tab = SettingsTab::Account;
                                            }
                                        } else {
                                            for (heading, pages) in [
                                                (
                                                    crate::i18n::tr("settings-group-user"),
                                                    &[
                                                        SettingsTab::Account,
                                                        SettingsTab::Profiles,
                                                        SettingsTab::Encryption,
                                                        SettingsTab::Privacy,
                                                        SettingsTab::Connections,
                                                    ][..],
                                                ),
                                                (
                                                    crate::i18n::tr("settings-group-app"),
                                                    &[
                                                        SettingsTab::VoiceVideo,
                                                        SettingsTab::Notifications,
                                                        SettingsTab::Sounds,
                                                        SettingsTab::Keybinds,
                                                        SettingsTab::Appearance,
                                                        SettingsTab::Language,
                                                        SettingsTab::Accessibility,
                                                        SettingsTab::StreamerMode,
                                                        SettingsTab::Advanced,
                                                        SettingsTab::Help,
                                                    ][..],
                                                ),
                                                (crate::i18n::tr("settings-group-community"), &[SettingsTab::Server][..]),
                                            ] {
                                                let visible: Vec<_> = pages
                                                    .iter()
                                                    .copied()
                                                    .filter(|page| page.matches(&query))
                                                    .collect();
                                                if visible.is_empty() {
                                                    continue;
                                                }
                                                controls::nav_group(ui, heading);
                                                for page in visible {
                                                    if controls::nav_item(
                                                        ui,
                                                        ("settings-nav", page as u8),
                                                        page.label(),
                                                        self.settings_tab == page,
                                                    )
                                                    .clicked()
                                                    {
                                                        if self.settings_tab != page {
                                                            self.stop_source_preview();
                                                            self.stop_settings_mic_test();
                                                        }
                                                        self.settings_tab = page;
                                                        if page == SettingsTab::Encryption
                                                            && self.session.is_some()
                                                        {
                                                            self.send(Command::CryptoRefresh);
                                                        }
                                                    }
                                                }
                                                ui.add_space(12.0);
                                                controls::divider(ui);
                                            }
                                        }
                                        if self.session.is_some()
                                            && controls::nav_item(
                                                ui,
                                                "settings-log-out",
                                                crate::i18n::tr("settings-log-out"),
                                                false,
                                            )
                                            .clicked()
                                        {
                                            self.close_settings();
                                            if self.central_account.provider.is_some() {
                                                self.sign_out_relay();
                                            } else {
                                                self.stop_media();
                                                self.send(Command::Logout);
                                            }
                                        }
                                        ui.add_space(16.0);
                                        controls::description(
                                            ui,
                                            &crate::build_metadata::current().label(),
                                        );
                                        controls::description(ui, crate::i18n::tr("settings-tagline"));
                                    });
                            });
                    });
                egui::SidePanel::right("settings-close-gutter")
                    .exact_width(64.0)
                    .resizable(false)
                    .frame(
                        egui::Frame::none()
                            .fill(c_bg())
                            .inner_margin(Margin::symmetric(16.0, 18.0)),
                    )
                    .show_inside(ui, |ui| {
                        // Reserve the gutter here; draw its controls last at
                        // viewport-bound coordinates so wide content cannot move them.
                        ui.allocate_space(Vec2::new(32.0, 60.0));
                    });
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::none()
                            .fill(c_bg())
                            .inner_margin(Margin::symmetric(24.0, 22.0)),
                    )
                    .show_inside(ui, |ui| {
                        ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
                        if self.prefs.audio != self.audio_applied {
                            egui::TopBottomPanel::bottom("settings-save-bar")
                                .frame(
                                    egui::Frame::none()
                                        .fill(c_rail())
                                        .rounding(6.0)
                                        .inner_margin(Margin::same(12.0)),
                                )
                                .show_inside(ui, |ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label("Your audio settings have changed.");
                                        if ui.add(secondary("Reset")).clicked() {
                                            self.stop_settings_mic_test();
                                            self.sound_settings.discard_import(None);
                                            self.prefs.audio = self.audio_applied.clone();
                                            self.save_preferences();
                                        }
                                        if ui.add(primary("Save changes")).clicked() {
                                            self.apply_audio_settings();
                                        }
                                    });
                                    controls::description(
                                        ui,
                                        "Changing a device reconnects your current voice call.",
                                    );
                                });
                        }
                        if let Some(error) = &self.error {
                            egui::Frame::none()
                                .fill(c_panel())
                                .rounding(6.0)
                                .inner_margin(Margin::same(12.0))
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::Label::new(RichText::new(error).color(c_bad()))
                                            .wrap(true),
                                    );
                                });
                            ui.add_space(12.0);
                        }
                        if let Some((notice, _)) = &self.notice {
                            ui.add(
                                egui::Label::new(RichText::new(notice).color(c_good())).wrap(true),
                            );
                            ui.add_space(12.0);
                        }
                        let capture_bottom =
                            self.settings_scroll_bottom && self.capture_path.is_some();
                        if self.settings_tab == SettingsTab::VoiceVideo
                            && self.voice_video_tab == VoiceVideoTab::Voice
                        {
                            // Pinned under the page (above Save changes) so it stays in
                            // view while settings scroll, without pushing the title down.
                            egui::TopBottomPanel::bottom("settings-voice-delay-counter")
                                .show_separator_line(false)
                                .frame(
                                    egui::Frame::none()
                                        .fill(c_rail())
                                        .rounding(6.0)
                                        .inner_margin(Margin::symmetric(12.0, 8.0))
                                        .outer_margin(Margin { top: 10.0, ..Default::default() }),
                                )
                                .show_inside(ui, |ui| {
                                    voice_delay_counter(ui, &self.prefs.audio, &self.audio_applied, self.media.as_ref().and_then(|m| m.network_stats().output_timing).map(|t| t.period_ms));
                                    if let Some(stats) = self.media.as_ref().filter(|m| m.is_active()).map(|m| m.network_stats()) {
                                        // The active voice route, as in the connection panel.
                                        let voice = crate::voice_connection::Status::from_stats(&stats);
                                        if let Some(rtt) = voice.rtt_ms {
                                            let loss = voice.voice.map(|v| format!(" · {:.1} % incoming loss", v.loss_percent)).unwrap_or_default();
                                            controls::description(ui, &format!("Measured voice round trip on the active route: {rtt:.1} ms{loss} · shown separately, not added to the one-way budget"));
                                        }
                                    }
                                });
                        }
                        let scroll = page_scroll(
                            (
                                "settings-page",
                                self.settings_tab as u8,
                                self.voice_video_tab as u8,
                            ),
                            capture_bottom,
                        );
                        scroll.show(ui, |ui| {
                            // Readable lines and consistent controls at wide desktop sizes.
                            ui.set_max_width(ui.available_width().min(800.0));
                            match self.settings_tab {
                                SettingsTab::Account => self.account_page(ui),
                                SettingsTab::Profiles => self.profiles_page(ui),
                                SettingsTab::Friends => self.friends_page(ui),
                                SettingsTab::Events => self.events_page(ui),
                                SettingsTab::Mentions => self.mention_inbox_page(ui),
                                SettingsTab::Encryption => self.encryption_page(ui),
                                SettingsTab::Privacy => self.privacy_page(ui),
                                SettingsTab::Connections => self.connections_page(ui),
                                SettingsTab::VoiceVideo => self.voice_video_page(ui),
                                SettingsTab::Appearance => self.appearance_page(ui),
                                SettingsTab::Accessibility => self.accessibility_page(ui),
                                SettingsTab::Notifications => self.notifications_page(ui),
                                SettingsTab::Sounds => self.sounds_page(ui),
                                SettingsTab::Keybinds => self.keybinds_page(ui),
                                SettingsTab::Advanced => self.advanced_page(ui),
                                SettingsTab::Help => self.help_page(ui),
                                SettingsTab::Language => self.language_page(ui),
                                SettingsTab::StreamerMode => self.streamer_page(ui),
                                SettingsTab::Server => {
                                    self.server_settings_ui(ui);
                                }
                            }
                            ui.add_space(32.0);
                            if self.settings_scroll_bottom {
                                ui.scroll_to_cursor(Some(Align::BOTTOM));
                                if self.capture_path.is_none() {
                                    self.settings_scroll_bottom = false;
                                }
                            }
                        });
                    });
                let close_rect = settings_close_rect(rect);
                ui.allocate_ui_at_rect(close_rect, |ui| {
                    ui.set_clip_rect(rect);
                    ui.vertical_centered(|ui| {
                        if icon_button_sized(ui, 32.0, Icon::Close, false, crate::i18n::tr("settings-close")).clicked() {
                            self.close_settings();
                        }
                        ui.add(egui::Label::new(RichText::new("ESC").size(11.0).color(c_muted())).wrap(false));
                    });
                });
            });
        let after = (
            self.compact,
            self.ui_scale,
            self.prefs.notifications,
            self.prefs.notification_previews,
            self.prefs.mentions_only,
            self.prefs.remember_drafts,
            self.prefs.remember_session,
            self.prefs.reduced_motion,
            self.prefs.ptt_key,
            self.prefs.appearance.clone(),
            self.prefs.screen_options,
            self.prefs.camera_options,
        );
        if before != after {
            if before.0 != after.0 || before.1 != after.1 {
                self.row_heights = RowHeights::default();
            }
            if before.1 != after.1 {
                ctx.set_zoom_factor(self.ui_scale);
            }
            if before.6 != after.6 {
                self.send(Command::RememberSession {
                    enabled: self.prefs.remember_session,
                });
            }
            if before.8 != after.8 {
                if let Some(media) = &mut self.media {
                    media.set_push_to_talk_key(self.prefs.ptt_key);
                }
            }
            self.defer_preferences();
        }
        if audio_before != self.prefs.audio {
            // Edits are heard live; device edits reopen only the preview's streams.
            self.sync_microphone_preview();
            // The pinned counter is drawn before controls; refresh it immediately.
            ctx.request_repaint();
        }
        if before.8 != after.8 && self.mic_test && self.prefs.audio.transmission == TransmissionMode::PushToTalk {
            self.notice = Some((format!("Hold {} to hear yourself.", ptt_key_name(self.prefs.ptt_key)), Instant::now()));
        }
    }

    fn account_page(&mut self, ui: &mut egui::Ui) {
        controls::page_heading(
            ui,
            "My account",
            "Manage your Relay account and your access to this community.",
        );
        self.central_account_settings(ui);
        self.account_link_settings(ui);
        let Some(user) = self.session.as_ref().map(|session| session.user.clone()) else {
            controls::description(ui, "Connect to a community to manage your account.");
            return;
        };
        egui::Frame::none()
            .fill(c_panel())
            .rounding(8.0)
            .show(ui, |ui| {
                let (cover, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 70.0), Sense::hover());
                ui.painter().rect_filled(
                    cover,
                    Rounding {
                        nw: 8.0,
                        ne: 8.0,
                        sw: 0.0,
                        se: 0.0,
                    },
                    c_accent(),
                );
                egui::Frame::none()
                    .inner_margin(Margin::same(20.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            self.user_avatar(ui, &user, 64.0, false);
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(profile_ui::display_name(&user))
                                        .size(font_size(22.0))
                                        .strong(),
                                );
                                controls::description(
                                    ui,
                                    &format!(
                                        "{} · {}",
                                        self.bootstrap
                                            .as_ref()
                                            .map(|b| b.server_name.as_str())
                                            .unwrap_or("Community"),
                                        user.role
                                    ),
                                );
                            });
                        });
                        ui.add_space(20.0);
                        controls::nav_group(ui, "USERNAME");
                        ui.label(&user.username);
                        ui.add_space(12.0);
                        egui::CollapsingHeader::new("Advanced")
                            .id_source(("account-advanced", &self.login.url, &user.id))
                            .default_open(false)
                            .show(ui, |ui| {
                                controls::nav_group(ui, "ACCOUNT ID");
                                controls::description(ui, &user.id);
                                if ui.small_button("Copy account ID").clicked() {
                                    ui.output_mut(|output| output.copied_text = user.id.clone());
                                }
                            });
                    });
            });
        ui.add_space(20.0);
        if ui.add(secondary("Edit profile")).clicked() {
            self.settings_tab = SettingsTab::Profiles;
        }
        self.account_settings_ui(ui);
    }

    fn privacy_page(&mut self, ui: &mut egui::Ui) {
        controls::page_heading(ui, "Privacy & safety", "Control what this PC remembers.");
        if let Some(error) = &self.preferences_storage_error {
            ui.add(egui::Label::new(RichText::new(error).color(c_bad())).wrap(true));
            controls::description(ui, "Your existing preferences file was preserved. If it cannot be unlocked, settings stay in memory for this session; restore the original file and restart Relay.");
            controls::divider(ui);
        }
        if self.central_account.provider.is_some() {
            self.stay_signed_in_control(ui);
        } else {
            controls::switch_row(
                ui,
                "remember-login",
                "Remember my login",
                "Keep this community's session in the Windows credential vault.",
                &mut self.prefs.remember_session,
            );
        }
        controls::divider(ui);
        controls::switch_row(
            ui,
            "remember-drafts",
            "Remember message drafts",
            "Restore drafts and unconfirmed outgoing messages after restarting Relay. They are protected by Windows for this PC's user account. Turning this off keeps them only until Relay closes.",
            &mut self.prefs.remember_drafts,
        );
        ui.collapsing("Clear drafts and unsent messages on this PC", |ui| {
        controls::description(ui, "This affects all your communities on this PC. Messages already delivered are kept.");
        if ui.add(secondary("Clear saved drafts")).clicked() {
            self.prefs.conversations.clear_drafts();
            self.drafts = DraftStore::default();
            self.scoped_drafts.clear();
            self.draft.clear();
            self.attachments.clear();
            self.reply = None;
            self.save_preferences();
            self.notice = Some(("Saved drafts cleared".into(), Instant::now()));
        }
        if !self.outbox.is_empty() {
            controls::description(ui, &format!("{} unconfirmed outgoing messages are kept on this PC. Retry them in their original conversations. Removing saved attempts does not delete messages already delivered.", self.outbox.iter().count()));
            if ui.add_enabled(self.pending_sends.is_empty() && self.outbox_pending.is_empty(), secondary("Clear saved outgoing messages"))
                .on_hover_text("Remove saved outgoing attempts for every community on this PC.")
                .clicked() {
                self.outbox.clear();
                self.outgoing_messages.retain(|(_, _, _, confirmed)| *confirmed);
                self.send_ids.clear();
                self.save_preferences();
                self.notice = Some(("Saved outgoing messages cleared from this PC".into(), Instant::now()));
            }
        }
        });
        controls::divider(ui);
        controls::section_heading(ui,"Community privacy","The server's owner controls access and retention. Private channels and direct messages follow server permissions.");
        controls::description(ui,"Passwords are never stored in your local preferences. Signing out revokes the current server session.");
        controls::section_heading(
            ui,
            "Encryption privacy",
            "Verify devices in Encryption settings before sharing protected messages or calls.",
        );
        controls::description(ui,"The server cannot recover your encryption keys. Account, channel, membership, timing and traffic metadata remain visible to the server.");
        controls::divider(ui);
        self.game_activity_settings(ui);
    }

    /// New invitations prefer iroh; joined communities retain their saved route.
    fn connection_route_settings(&mut self, ui: &mut egui::Ui) {
        let capabilities = crate::route_choice::Capabilities::current();
        controls::nav_group(ui, "HOW TO CONNECT");
        controls::description(
            ui,
            "Used when you join a community with an invitation. Communities you already joined keep the way they connect.",
        );
        let mut changed = false;
        for mode in crate::route_choice::ConnectionMode::ALL {
            let unavailable =
                mode == crate::route_choice::ConnectionMode::Iroh && !capabilities.iroh;
            ui.add_enabled_ui(!unavailable, |ui| {
                changed |= ui
                    .radio_value(&mut self.prefs.connection.mode, mode, mode.label())
                    .changed();
            });
            let explanation = if unavailable {
                "iroh is not included in this copy of Relay. Your saved choice is kept."
            } else if mode == crate::route_choice::ConnectionMode::PreferIroh && !capabilities.iroh {
                "iroh is not included in this copy. Use a direct address offered by the invitation, or choose Tailscale below."
            } else {
                mode.explanation()
            };
            ui.horizontal(|ui| {
                ui.add_space(24.0);
                ui.add(egui::Label::new(RichText::new(explanation).color(c_muted())).wrap(true));
            });
        }
        if unavailable_choice_saved(&self.prefs.connection, capabilities) {
            controls::description(ui, "Your saved iroh-only choice needs a copy of Relay with iroh. Choose another option here if you want a different connection.");
        }
        ui.collapsing("Advanced", |ui| {
            changed |= ui
                .checkbox(
                    &mut self.prefs.connection.allow_plain_public_login,
                    "Allow signing in without encryption over the internet",
                )
                .changed();
            controls::description(
                ui,
                "Only for an address that starts with http:// and is not on your home network. Anyone on the way can read your password. Automatic never uses such an address unless this is on. If you need it only once, Relay asks when you join.",
            );
        });
        if changed {
            self.save_preferences();
        }
        controls::divider(ui);
    }

    fn connections_page(&mut self, ui: &mut egui::Ui) {
        controls::page_heading(
            ui,
            "Connections",
            "How Relay connects, and your saved self-hosted communities.",
        );
        controls::section_heading(ui, "Your communities", "Manage the servers you have joined.");
        if self.prefs.communities.is_empty() {
            controls::description(ui, "Your joined communities will appear here.");
        }
        for community in self.prefs.communities.clone() {
            egui::Frame::none()
                .fill(c_card())
                .rounding(6.0)
                .inner_margin(Margin::same(16.0))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&community.name).strong());
                            controls::description(ui, &community.url);
                        });
                        if community.url == self.login.url {
                            ui.label(RichText::new("Connected").color(c_good()));
                        } else if ui.add(secondary("Switch")).clicked() {
                            self.switch_community(community.url.clone());
                            self.close_settings();
                        }
                    });
                });
            ui.add_space(12.0);
        }
        if ui.add(primary("Add a community")).clicked() {
            self.open_community_dialog();
        }
        controls::divider(ui);
        controls::section_heading(ui, "Connection preferences", "Used for new invitations. Existing communities keep their connection.");
        controls::description(ui, &format!("Current choice: {}", self.prefs.connection.mode.label()));
        if unavailable_choice_saved(&self.prefs.connection, crate::route_choice::Capabilities::current()) {
            ui.label(RichText::new("Your saved connection method is unavailable in this copy of Relay.").color(c_bad()));
        }
        ui.collapsing("Change connection method", |ui| self.connection_route_settings(ui));
    }

    fn voice_video_page(&mut self, ui: &mut egui::Ui) {
        controls::page_heading(
            ui,
            "Voice & video",
            "Make sure you sound and look your best.",
        );
        ui.horizontal(|ui| {
            for (page, label) in [
                (VoiceVideoTab::Voice, "Voice"),
                (VoiceVideoTab::VoiceChain, "Voice chain"),
                (VoiceVideoTab::Video, "Video"),
                (VoiceVideoTab::Debugging, "Troubleshooting"),
            ] {
                if controls::top_tab(
                    ui,
                    ("voice-video", page as u8),
                    label,
                    self.voice_video_tab == page,
                )
                .clicked()
                {
                    if self.voice_video_tab != page {
                        self.stop_source_preview();
                        self.stop_settings_mic_test();
                    }
                    self.voice_video_tab = page;
                }
            }
        });
        controls::divider(ui);
        match self.voice_video_tab {
            VoiceVideoTab::Voice => {
                self.voice_page(ui);
                // Next to the pinned delay budget it explains.
                ui.add_space(16.0);
                voice_delay_details(
                    ui,
                    &self.prefs.audio,
                    self.media
                        .as_ref()
                        .and_then(|m| m.network_stats().output_timing)
                        .map(|t| t.period_ms),
                );
            }
            VoiceVideoTab::VoiceChain => self.voice_chain_page(ui),
            VoiceVideoTab::Video => self.video_page(ui),
            VoiceVideoTab::Debugging => self.debug_page(ui),
        }
    }

    pub(super) fn microphone_preview_ui(&mut self, ui: &mut egui::Ui) {
        use crate::self_listen as listen;
        controls::section_heading(ui, "Listen to Myself", "Hear your microphone through the same processing as a call, on your selected output device.");
        let in_call = self.voice_channel.is_some() || self.joining_voice.is_some();
        let can_start = self.media.is_some() && !in_call;
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(self.mic_test || can_start,
                primary(if self.mic_test { "Stop Listening" } else { "Listen to Myself" })).clicked() {
                if self.mic_test {
                    self.stop_settings_mic_test();
                } else if let Some(media) = &mut self.media {
                    if self.error.as_deref().is_some_and(|error| error.starts_with("Microphone preview:")) {
                        self.error = None;
                    }
                    media.set_push_to_talk_key(self.prefs.ptt_key);
                    let draft = crate::device_follow::effective(&self.prefs.audio, &self.inventory.audio.inputs, &self.inventory.audio.outputs);
                    let draft = if self.inventory_loaded { draft } else { self.prefs.audio.clone() };
                    match media.preview_microphone(draft) {
                        Ok(()) => {
                            self.mic_test = true;
                            self.mic_meter = Some(listen::LevelAnalyzer::new(Instant::now()));
                        }
                        Err(error) => self.error = Some(format!("Microphone preview: {error}")),
                    }
                }
            }
            if self.mic_test {
                ui.label(RichText::new("Only you hear this · nothing is sent or saved").color(c_muted()));
            } else if ui.add_enabled(can_start, secondary("Guided sound setup")).clicked() {
                self.close_settings();
                self.open_audio_setup();
            }
        });
        if !self.mic_test {
            self.mic_meter = None;
            controls::description(ui, if in_call {
                "Leave the current call to test here."
            } else {
                "Use headphones to avoid feedback. Changes you make below are heard immediately; Save changes applies them to calls."
            });
            return;
        }
        let now = Instant::now();
        let meter = self.media.as_ref().and_then(MediaEngine::microphone_preview_meter);
        let analyzer = self.mic_meter.get_or_insert_with(|| listen::LevelAnalyzer::new(now));
        let (sample, input_period, output_period, key_held) = meter.unwrap_or_default();
        let reading = analyzer.update(sample, &self.prefs.audio, key_held, now);
        microphone_meter(ui, reading, listen::threshold_db(&self.prefs.audio), self.muted);
        let key = ptt_key_name(self.prefs.ptt_key);
        let color = match reading.advice {
            listen::Advice::Good => c_good(),
            listen::Advice::NoSignal | listen::Advice::Clipping(_) | listen::Advice::ActivationClosed => c_bad(),
            listen::Advice::TooQuiet | listen::Advice::TooLoud => c_accent(),
            _ => c_text(),
        };
        let prefix = if reading.advice.is_problem() { "⚠ " } else { "" };
        ui.add(egui::Label::new(RichText::new(format!("{prefix}{}", reading.advice.text(key))).color(color)).wrap(true));
        let mut latency = listen::loop_latency(&self.prefs.audio, input_period, output_period);
        if self.prefs.audio.noise_suppression && self.prefs.audio.noise_model.comparison().is_some() {
            let packet = self.prefs.audio.packet_samples();
            let batch = self.media.as_ref().map_or(packet, |media| media.model_comparison_batch(packet));
            latency.ms += (self.prefs.audio.noise_model.suppression_ms_for(batch) - self.prefs.audio.noise_model.suppression_ms_for(packet)) as f32;
        }
        controls::description(ui, &latency.label());
        egui::CollapsingHeader::new("Which settings matter?")
            .id_source("listen-to-myself-guide")
            .show(ui, |ui| {
                controls::description(ui, "Input device and Input Volume decide how loud you are. Aim for the green zone when you speak normally; the bar should never reach the right edge.");
                controls::description(ui, "Automatic microphone volume evens out your level and keeps Relay's gain from clipping. It cannot fix a microphone that is already too loud in Windows.");
                controls::description(ui, "Enhanced noise suppression removes background noise and keyboard and mouse clicks, and adds 10 ms. Echo cancellation removes Relay's own speaker sound from your microphone; with headphones you rarely need it.");
                controls::description(ui, "Input Mode: with voice activation, your speech must cross the marker on the Input Sensitivity bar below before others hear you. With push-to-talk, you are heard only while the key is held.");
                controls::description(ui, "Output device and Output Volume decide where and how loud you hear others. Receive latency changes call delay. Audio per packet can also change the buffering used by experimental models in this test.");
            });
    }

    /// Discord-style Input Sensitivity: the live level the gate measures, with
    /// the threshold drawn and dragged on that same dB scale.
    fn input_sensitivity_ui(&mut self, ui: &mut egui::Ui) {
        use crate::self_listen::{db, meter_fraction, METER_FLOOR_DB};
        use crate::voice_gate::CLOSE_RATIO;
        controls::nav_group(ui, "INPUT SENSITIVITY");
        let mut automatic = self.prefs.audio.automatic_sensitivity();
        if controls::switch_row(
            ui,
            "automatic-input-sensitivity",
            "Automatically determine input sensitivity",
            "Recommended. Relay follows the quiet between your words and opens for speech.",
            &mut automatic,
        )
        .changed()
        {
            self.prefs.audio.automatic_sensitivity = Some(automatic);
        }
        let now = Instant::now();
        let reading = self.media.as_ref().and_then(MediaEngine::voice_gate_meter);
        let (level, live) = match reading {
            Some(reading) => self.gate_display.update(reading, now),
            None => (0.0, false),
        };
        let threshold = if automatic {
            reading.map(|r| r.threshold).filter(|t| *t > 0.0)
        } else {
            Some(self.prefs.audio.activation_threshold)
        };
        let width = ui.available_width().max(160.0);
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(width, 28.0),
            if automatic {
                egui::Sense::hover()
            } else {
                egui::Sense::click_and_drag()
            },
        );
        let x = |level_db: f32| rect.left() + rect.width() * meter_fraction(level_db);
        if !automatic {
            if let Some(pointer) = response.interact_pointer_pos() {
                let fraction = ((pointer.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
                let picked = METER_FLOOR_DB + fraction * -METER_FLOOR_DB;
                self.prefs.audio.activation_threshold = 10f32.powf(picked / 20.0).clamp(0.001, 0.5);
            }
        }
        let close_offset_db = 20.0 * CLOSE_RATIO.log10();
        let painter = ui.painter_at(rect);
        let track = rect.shrink2(egui::vec2(0.0, 8.0));
        painter.rect_filled(track, 6.0, c_card());
        let level_db = db(level);
        let open_db = threshold.map(db);
        let above = open_db.is_some_and(|t| level_db >= t);
        let fill = egui::Rect::from_min_max(track.min, egui::pos2(x(level_db), track.bottom()));
        painter.rect_filled(
            fill,
            6.0,
            if above {
                c_good()
            } else {
                c_muted().gamma_multiply(0.8)
            },
        );
        if let Some(open_db) = open_db {
            let tx = x(open_db);
            // The band where an already open gate stays open (hysteresis).
            painter.rect_filled(
                egui::Rect::from_x_y_ranges(x(open_db + close_offset_db)..=tx, track.y_range()),
                0.0,
                c_text().gamma_multiply(0.08),
            );
            let stroke = egui::Stroke::new(2.0_f32, if automatic { c_muted() } else { c_text() });
            painter.line_segment(
                [egui::pos2(tx, rect.top() + 2.0), egui::pos2(tx, rect.bottom() - 2.0)],
                stroke,
            );
            if !automatic {
                painter.circle_filled(egui::pos2(tx, rect.center().y), 7.0, c_text());
                painter.circle_stroke(
                    egui::pos2(tx, rect.center().y),
                    7.0,
                    egui::Stroke::new(1.0_f32, c_line()),
                );
            }
        }
        painter.rect_stroke(track, 6.0, egui::Stroke::new(1.0_f32, c_line()));
        let response = if automatic {
            response.on_hover_text("Automatic sensitivity moves this marker by itself.")
        } else {
            response.on_hover_text("Drag the marker. Speech louder than the marker is sent.")
        };
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Slider,
                open_db.map_or("Input sensitivity: automatic".to_owned(), |t| {
                    format!("Input sensitivity {t:.0} dB")
                }),
            )
        });
        sensitivity_readout(ui, level_db, open_db, live, self.muted, reading.is_some_and(|r| r.open));
        if live {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
        controls::description(ui, "Use Listen to Myself or a call to see your microphone level.");
        ui.scope(|ui| {
            let mut threshold_db = if automatic {
                open_db.unwrap_or_else(|| db(self.prefs.audio.activation_threshold))
            } else {
                db(self.prefs.audio.activation_threshold)
            };
            if ui.add_enabled_ui(!automatic, |ui| {
                controls::slider_f32(ui, "input-threshold", if automatic { "Threshold · Automatic" } else { "Threshold" },
                    "", &mut threshold_db, -60.0..=-6.0, " dB")
            }).inner.changed()
            {
                self.prefs.audio.activation_threshold = 10f32.powf(threshold_db / 20.0).clamp(0.001, 0.5);
            }
        });
        egui::CollapsingHeader::new("Gate timing")
            .id_source("voice-gate-timing")
            .show(ui, |ui| {
                ui.spacing_mut().slider_width = (ui.available_width() - 160.0).max(40.0);
                ui.add(
                    egui::Slider::new(
                        &mut self.prefs.audio.activation_attack_ms,
                        0..=crate::voice_gate::MAX_ATTACK_MS,
                    )
                    .suffix(" ms")
                    .text("Attack"),
                );
                ui.add(
                    egui::Slider::new(&mut self.prefs.audio.activation_hold_ms, 0..=1000)
                        .step_by(10.0)
                        .suffix(" ms")
                        .text("Hold"),
                );
                ui.add(
                    egui::Slider::new(
                        &mut self.prefs.audio.activation_release_ms,
                        0..=crate::voice_gate::MAX_RELEASE_MS,
                    )
                    .step_by(5.0)
                    .suffix(" ms")
                    .text("Release"),
                );
                controls::description(ui, "Attack fades your voice in when the gate opens. Hold keeps it open through short pauses. Release fades it out instead of cutting it off. You hear changes immediately.");
            });
        // Heard live in a running call; Save changes keeps it, Reset or closing restores.
        if self.voice_channel.is_some() {
            if let Some(media) = &self.media {
                media.preview_gate(&self.prefs.audio);
            }
        }
    }

    /// Discord-style choice: Enhanced (clicks too), Standard (RNNoise), Studio
    /// (DPDFNet: music and other voices too, 60 ms) or None.
    fn noise_suppression_ui(&mut self, ui: &mut egui::Ui) {
        use crate::audio_settings::NoiseModel;
        use crate::click_suppression::NoiseStrength;
        controls::nav_group(ui, "NOISE SUPPRESSION");
        let batch = self.media.as_ref().map_or(self.prefs.audio.packet_samples(), |media| media.model_comparison_batch(self.prefs.audio.packet_samples()));
        let audio = &mut self.prefs.audio;
        let mut choice = match (audio.noise_suppression, audio.noise_model) {
            (false, _) => None,
            (true, model) => Some(model),
        };
        for (option, label, body) in [
            (Some(NoiseModel::RECOMMENDED), "Enhanced (recommended)", "Reduce background noise and keyboard clicks while keeping your voice clear."),
            (None, "None", "No noise filter. Other microphone settings still apply."),
        ] {
            controls::radio_value(ui, ("noise-model", label), &mut choice, option, label, body);
        }
        if let (Some(removed), Some(NoiseModel::Enhanced)) = (audio.removed_noise_model, choice) {
            controls::description(ui, &format!("{} is no longer included in Relay, so your saved choice now uses Enhanced.", removed.label()));
        }
        egui::CollapsingHeader::new("Compare voice models")
            .default_open(choice.is_some_and(|model| model != NoiseModel::RECOMMENDED))
            .show(ui, |ui| {
                controls::description(ui, "Use Listen to Myself above to compare. Changes are heard live; Save changes keeps your choice for calls. Enhanced remains the recommended default.");
                egui::ComboBox::from_id_source("voice-model-comparison")
                    .width(ui.available_width().min(320.0))
                    .selected_text(choice.map_or("None", NoiseModel::label))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut choice, None, "None · No noise filter");
                        for model in NoiseModel::ALL.into_iter().filter(|model| model.is_built_in()) {
                            #[cfg(not(feature = "native-rtc"))]
                            if matches!(model, NoiseModel::WebRtc | NoiseModel::RnNoiseThenWebRtc | NoiseModel::WebRtcThenRnNoise) { continue; }
                            ui.selectable_value(&mut choice, Some(model), format!("{} · ~{} ms", model.label(), model.suppression_ms_for(batch)));
                        }
                    });
                if let Some(model) = choice {
                    controls::description(ui, model.description());
                    controls::description(ui, &format!("Estimated added filter delay: {} ms. Includes model buffering and worker handoff; your audio devices add more delay.", model.suppression_ms_for(batch)));
                }
                controls::description(ui, "Automatic volume (Relay / Sonora), speech detection (Silero) and receive buffering are separate controls. Keep them the same for a fair model comparison.");
            });
        if choice.is_some() && self.mic_test {
                let status = self.media.as_ref().map_or(crate::audio_model_lab::Status::Idle, MediaEngine::noise_model_status);
                controls::description(ui, status.label());
        }
        audio.noise_suppression = choice.is_some();
        if let Some(model) = choice {
            audio.noise_model = model;
        }
        if choice == Some(NoiseModel::Enhanced) {
            egui::CollapsingHeader::new("Adjust Enhanced strength").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Strength").color(c_muted()));
                for strength in [NoiseStrength::Low, NoiseStrength::Normal, NoiseStrength::High] {
                    if ui
                        .selectable_label(audio.noise_strength == strength, strength.label())
                        .clicked()
                    {
                        audio.noise_strength = strength;
                    }
                }
            });
            controls::description(ui, match audio.noise_strength {
                NoiseStrength::Low => "Low: clicks between your words are softened; your voice is never touched.",
                NoiseStrength::Normal => "Normal: clicks between words are removed and softened while you talk; noise that is not voice is lowered.",
                NoiseStrength::High => "High: as quiet as possible while you game or type. Quiet word endings can sound a little thinner.",
            });
            });
        }
    }

    fn voice_page(&mut self, ui: &mut egui::Ui) {
        let width = ui.available_width();
        if width >= 480.0 {
            ui.columns(2, |columns| {
                controls::device_combo(
                    &mut columns[0],
                    "settings-input",
                    "INPUT DEVICE",
                    &mut self.prefs.audio.input_device,
                    &self.inventory.audio.inputs,
                );
                controls::device_combo(
                    &mut columns[1],
                    "settings-output",
                    "OUTPUT DEVICE",
                    &mut self.prefs.audio.output_device,
                    &self.inventory.audio.outputs,
                );
                percent_slider(
                    &mut columns[0],
                    "INPUT VOLUME",
                    &mut self.prefs.audio.microphone_gain,
                    0.0..=4.0,
                );
                percent_slider(
                    &mut columns[1],
                    "OUTPUT VOLUME",
                    &mut self.prefs.audio.playback_volume,
                    0.0..=2.0,
                );
            });
        } else {
            controls::device_combo(
                ui,
                "settings-input",
                "INPUT DEVICE",
                &mut self.prefs.audio.input_device,
                &self.inventory.audio.inputs,
            );
            percent_slider(
                ui,
                "INPUT VOLUME",
                &mut self.prefs.audio.microphone_gain,
                0.0..=4.0,
            );
            controls::device_combo(
                ui,
                "settings-output",
                "OUTPUT DEVICE",
                &mut self.prefs.audio.output_device,
                &self.inventory.audio.outputs,
            );
            percent_slider(
                ui,
                "OUTPUT VOLUME",
                &mut self.prefs.audio.playback_volume,
                0.0..=2.0,
            );
        }
        if ui
            .small_button(if self.inventory_rx.is_some() {
                "Finding devices…"
            } else {
                "Refresh devices"
            })
            .clicked()
        {
            self.refresh_devices();
        }
        bluetooth_hint(ui, &self.inventory.audio, &self.prefs.audio);
        self.microphone_preview_ui(ui);
        controls::divider(ui);
        controls::section_heading(
            ui,
            "Input Mode",
            "Choose how your microphone is transmitted.",
        );
        for mode in [
            TransmissionMode::VoiceActivation,
            TransmissionMode::PushToTalk,
            TransmissionMode::Continuous,
        ] {
            controls::radio_value(
                ui,
                ("input-mode", mode as u32),
                &mut self.prefs.audio.transmission,
                mode,
                transmission_label(mode),
                match mode {
                    TransmissionMode::VoiceActivation => {
                        "Automatically transmit while you are speaking."
                    }
                    TransmissionMode::PushToTalk => "Only transmit while your shortcut is held.",
                    TransmissionMode::Continuous => {
                        "Keep transmitting until you mute your microphone."
                    }
                },
            );
        }
        if self.prefs.audio.transmission == TransmissionMode::PushToTalk {
            self.ptt_control(ui);
        }
        if self.prefs.audio.transmission == TransmissionMode::VoiceActivation {
            self.input_sensitivity_ui(ui);
        }
        controls::divider(ui);
        controls::section_heading(
            ui,
            "Voice Processing",
            "Clean up background noise and speaker echo.",
        );
        self.noise_suppression_ui(ui);
        #[cfg(feature = "native-rtc")]
        controls::switch_row(
            ui,
            "echo-cancellation",
            "Echo Cancellation",
            "Reduce speaker echo. Relay adapts automatically; headphones usually need no correction.",
            &mut self.prefs.audio.echo_cancellation,
        );
        controls::switch_row(
            ui,
            "automatic-microphone-volume",
            "Keep microphone volume even",
            "Boost quieter speech automatically and limit loud peaks.",
            &mut self.prefs.audio.automatic_microphone_volume,
        );
        if self.prefs.audio.automatic_microphone_volume {
            use crate::audio_settings::AutomaticVolumeModel;
            egui::ComboBox::from_id_source("automatic-volume-model")
                .width(ui.available_width().min(320.0))
                .selected_text(match self.prefs.audio.automatic_volume_model {
                    AutomaticVolumeModel::Relay => "Relay · Standard",
                    AutomaticVolumeModel::Sonora => "Sonora · Experimental",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.prefs.audio.automatic_volume_model,
                        AutomaticVolumeModel::Relay, "Relay · Standard");
                    ui.selectable_value(&mut self.prefs.audio.automatic_volume_model,
                        AutomaticVolumeModel::Sonora, "Sonora · Experimental");
                });
            if self.prefs.audio.automatic_volume_model == AutomaticVolumeModel::Sonora {
                controls::description(ui,
                    "Try an alternative way to keep speech volume even. Use the microphone test to compare. Processes at least 10 ms at a time, including with shorter voice packets.");
            }
        }
        controls::switch_row(
            ui,
            "preserve-speech-start",
            "Keep the beginning of words",
            "Voice Activity includes the preceding 10 ms so quiet word beginnings are not cut off (20 ms with 20 ms packets). Adds that much speech delay; never records a push-to-talk lead-in.",
            &mut self.prefs.audio.preserve_speech_start,
        );
        controls::divider(ui);
        // Discord keeps network and codec choices under Advanced, after the voice basics.
        let reveal_direct = ui.ctx().data(|d| d.get_temp::<bool>(egui::Id::new("scroll-direct-voice"))).unwrap_or(false);
        let capture_expansion = self.capture_path.as_ref().and_then(|_| ui.ctx().data(|d| d.get_temp::<String>(egui::Id::new("settings-capture-expansion"))));
        egui::CollapsingHeader::new("Voice delay and connection stability").id_source("voice-stability-settings").open((capture_expansion.as_deref() == Some("voice-stability-settings")).then_some(true)).show(ui, |ui| {
        controls::switch_row(ui, "compare-silero-vad", "Compare speech detection",
            "Show Silero's speech estimate during a call or microphone test. It does not change your sound or decide when you transmit.",
            &mut self.prefs.audio.compare_silero_vad);
        if self.prefs.audio.compare_silero_vad {
            use crate::silero_vad::Reading;
            let reading = self.media.as_ref().map_or(Reading::Idle, MediaEngine::silero_reading);
            let label = match reading {
                Reading::Idle => "Silero: start the microphone test or unmute to compare.".into(),
                Reading::Warming => "Silero: preparing speech detection…".into(),
                Reading::Probability(p) => format!("Silero: {:.0}% speech probability · {}", p * 100.0,
                    if p >= 0.5 { "speech detected" } else { "no speech detected" }),
                Reading::Lagging => "Silero: analysis is behind. Your call continues normally.".into(),
                Reading::Unavailable => "Silero could not start. Your call continues normally.".into(),
            };
            controls::description(ui, &label);
        }
        controls::section_heading(
            ui,
            "Receive Latency",
            "Choose how much incoming voice Relay buffers before playback.",
        );
        let custom_mode_id = egui::Id::new("settings-custom-receive-latency");
        let mut latency_mode = if ui
            .ctx()
            .data(|data| data.get_temp::<bool>(custom_mode_id))
            .unwrap_or(false)
        {
            LatencyMode::Custom
        } else {
            self.prefs.audio.latency_mode()
        };
        let previous_mode = latency_mode;
        egui::ComboBox::from_id_source("settings-receive-latency")
            .width(ui.available_width().min(320.0))
            .selected_text(match latency_mode {
                LatencyMode::Adaptive => "Automatic · 10–80 ms · Recommended",
                LatencyMode::LowLatency => "Low latency · 10 ms · Stable networks",
                LatencyMode::Balanced => "Balanced · 40 ms",
                LatencyMode::Custom => "Custom receive buffer",
            })
            .show_ui(ui, |ui| {
                for (mode, label) in [
                    (LatencyMode::Adaptive, "Automatic · 10–80 ms · Recommended"),
                    (
                        LatencyMode::LowLatency,
                        "Low latency · 10 ms · Stable networks",
                    ),
                    (LatencyMode::Balanced, "Balanced · 40 ms"),
                    (LatencyMode::Custom, "Custom receive buffer"),
                ] {
                    let response = ui.selectable_value(&mut latency_mode, mode, label);
                    if response.clicked() || response.changed() {
                        ui.memory_mut(|memory| memory.close_popup());
                    }
                }
            });
        if latency_mode != previous_mode {
            self.prefs.audio.set_latency_mode(latency_mode);
            ui.ctx().data_mut(|data| {
                data.insert_temp(custom_mode_id, latency_mode == LatencyMode::Custom);
            });
        }
        if latency_mode == LatencyMode::Custom {
            ui.spacing_mut().slider_width = (ui.available_width() - 140.0).max(40.0);
            ui.add(
                egui::Slider::new(&mut self.prefs.audio.jitter_ms, 5..=120)
                    .step_by(5.0)
                    .suffix(" ms"),
            );
        }
        controls::description(ui,"Automatic is the default for new profiles. It starts at 10 ms and adds buffering separately for each speaker only when their audio arrives unevenly. Low latency uses a fixed 10 ms target with less room for uneven arrival, so use it on a stable wired or local connection. If audio breaks up, choose Automatic or Balanced. These are receive targets, not total call delay. Save changes applies your choice.");
        controls::nav_group(ui, "AUDIO PER PACKET");
        let mut packet_samples = self.prefs.audio.packet_samples();
        egui::ComboBox::from_id_source("settings-voice-packet-duration")
            .selected_text(format!("{} ms", self.prefs.audio.packet_duration_ms()))
            .show_ui(ui, |ui| {
                for (duration, label) in [
                    (120, "2.5 ms · 400 packets/s"),
                    (240, "5 ms · 200 packets/s"),
                    (480, "10 ms · 100 packets/s"),
                    (960, "20 ms · 50 packets/s"),
                ] {
                    let response = ui.selectable_value(&mut packet_samples, duration, label);
                    if response.clicked() || response.changed() {
                        ui.memory_mut(|memory| memory.close_popup());
                    }
                }
            });
        self.prefs.audio.set_packet_samples(packet_samples);
        controls::description(ui, "Shorter packets send audio sooner and use more network overhead. Everyone needs an updated Relay client to receive 2.5 ms packets. Noise suppression and echo cancellation process at least 10 ms at a time. Save changes applies your choice.");
        {
            use crate::audio_settings::LossRecovery;
            controls::nav_group(ui, "HELP OTHERS HEAR ME THROUGH BRIEF NETWORK LOSSES");
            let mut choice = self.prefs.audio.loss_recovery();
            for (option, label, body) in [
                (LossRecovery::Automatic, "Automatic (recommended)", "Turns on by itself when more than 2 in 100 of the packets you receive go missing, and off again after a clean minute. Adds about 4 ms of delay only while it is on."),
                (LossRecovery::Always, "Always", "Sends extra speech recovery data in every 10 or 20 ms packet. The displayed delay budget includes the extra codec delay."),
                (LossRecovery::Off, "Off", "The shortest codec delay. A lost packet is filled in by guessing."),
            ] {
                controls::radio_value(ui, ("loss-recovery", label), &mut choice, option, label, body);
            }
            self.prefs.audio.set_loss_recovery(choice);
            controls::description(ui, "Recovery needs the next packet to arrive on time and cannot repair every dropout.");
        }
        if self.prefs.audio.loss_recovery() != crate::audio_settings::LossRecovery::Off
            && self.prefs.audio.packet_samples() < 480
        {
            controls::description(ui, "Recovery is inactive with 2.5 or 5 ms packets. Choose 10 or 20 ms packets to use it.");
        }
        });
        ui.add_space(12.0);
        egui::CollapsingHeader::new("In-game voice tools").id_source("voice-gaming-settings").open((capture_expansion.as_deref() == Some("voice-gaming-settings")).then_some(true)).show(ui, |ui| {
        controls::description(ui, "Choose an overlay, quieter background apps, whispers or priority speakers. Each option applies with Save changes.");
        ui.checkbox(
            &mut self.prefs.audio.overlay_enabled,
            "Show speaking overlay",
        );
        if self.prefs.audio.overlay_enabled {
            ui.horizontal(|ui| {
                ui.label("Overlay position");
                ui.add(egui::DragValue::new(&mut self.prefs.audio.overlay_x).prefix("X "));
                ui.add(egui::DragValue::new(&mut self.prefs.audio.overlay_y).prefix("Y "));
            });
        }
        ui.checkbox(
            &mut self.prefs.audio.ducking_enabled,
            "Lower other applications while someone speaks",
        );
        if self.prefs.audio.ducking_enabled {
            ui.add(
                egui::Slider::new(&mut self.prefs.audio.ducking_volume, 0.0..=1.0)
                    .text("Other app volume"),
            );
        }
        ui.checkbox(
            &mut self.prefs.audio.whisper_enabled,
            "Enable private whispers - hold F8",
        );
        controls::description(ui, "Choose a person, a room or a squad from its voice member menu. Cross-room voice requires permission to join the destination room. Whisper uses a separately verified private conversation; if its keys are unavailable, no whisper audio is sent.");
        ui.checkbox(
            &mut self.prefs.audio.priority_enabled,
            "Enable priority speakers",
        );
        if self.prefs.audio.priority_enabled {
            ui.add(
                egui::Slider::new(&mut self.prefs.audio.priority_volume, 0.0..=1.0)
                    .text("Other speakers volume"),
            );
        }
        controls::description(ui, "Mark a priority speaker from their voice menu. The overlay works with windowed and borderless games; clicks pass through it.");
        });
        ui.add_space(12.0);
        egui::CollapsingHeader::new("Advanced audio and voice connections").id_source("voice-route-settings").open((reveal_direct || capture_expansion.as_deref() == Some("voice-route-settings")).then_some(true)).show(ui, |ui| {
        controls::description(ui, "Optional device and network tuning. Keep the defaults unless you need a different connection.");
        #[cfg(windows)]
        {
            ui.checkbox(&mut self.prefs.audio.low_latency_device, "Use the shortest supported Windows audio period").on_hover_text("Relay asks the device for its smallest supported shared audio period. If the device cannot use it, Relay automatically uses the normal audio driver. Other apps can keep playing audio.");
            controls::description(ui, "The actual device period appears in Troubleshooting during a call. Device timing is separate from the settings estimate.");
            ui.add_enabled(
                self.prefs.audio.low_latency_device,
                egui::Checkbox::new(&mut self.prefs.audio.short_output_buffer, "Keep less sound waiting in the Windows output buffer"),
            ).on_hover_text("Relay keeps one audio period queued in the Windows output buffer (never less than 2.5 ms) instead of filling the whole buffer, about two periods. You hear everyone that much sooner: 8 ms on a typical USB audio interface. The sound itself is unchanged. If Windows ever finds the buffer empty, Relay keeps one more period until you restart Relay or change the output device. Switch this off to fill the whole buffer again.");
            controls::description(ui, "Needs the shortest Windows audio period above. Troubleshooting shows how much is kept during a call.");
        }
        let direct_response = ui.checkbox(&mut self.prefs.audio.direct_voice_enabled, "Use a direct connection when faster").on_hover_text("Both participants must enable this. Your network address is shared with the other participant. Encrypted voice returns to the server if the direct route fails. If a server permission update is lost, it can take up to half a second to apply.");
        if ui
            .ctx()
            .data(|d| d.get_temp::<bool>(egui::Id::new("scroll-direct-voice")))
            .unwrap_or(false)
        {
            direct_response.scroll_to_me(Some(Align::Center));
            ui.ctx()
                .data_mut(|d| d.remove::<bool>(egui::Id::new("scroll-direct-voice")));
        }
        controls::description(ui, "Direct voice currently supports rooms with two people. Relay checks both participants and compares connection times; larger rooms, whispers and unavailable direct routes use the server.");
        ui.checkbox(&mut self.prefs.audio.local_voice_gateways, "Allow approved local voice gateways").on_hover_text("You can change this during a call. Save changes applies it immediately; the call also has an Enable/Stop control. Nothing is used until Relay has measured a complete working voice path through the gateway.");
        controls::description(ui, "Advanced. In a community, helpers need the accepted Voice gateway role under Hosts. In a private Friends call, either joined participant can volunteer by enabling this option; no server role is granted. Only people in that exact live call can use its gateway. Relay measures the full voice path before using it and falls back to the normal route if it fails. Relay's built-in private connection uses a separate gateway route, keeping your own call untouched. Other per-person tunnels keep their normal route. Voice stays encrypted as usual. Video uses a separate path.");
        ui.checkbox(
            &mut self.prefs.audio.voice_qos,
            "Mark voice packets as high priority",
        );
        controls::description(ui, "Turn off if your router has trouble with it. Applies when you next join a call; the network may ignore this hint.");
        ui.checkbox(
            &mut self.prefs.audio.tcp_fallback_enabled,
            "Use TCP voice if UDP is blocked",
        );
        controls::description(ui, "Account-free connections use this fallback automatically when voice packets cannot get through.");
        });
        controls::description(
            ui,
            "Save changes applies your voice settings. Live connection details and manual tuning are under Troubleshooting.",
        );
        controls::divider(ui);
        controls::section_heading(
            ui,
            "What You Hear",
            "How Relay plays the people in your call.",
        );
        controls::switch_row(
            ui,
            "level-voices",
            "Make everyone the same volume",
            "Turns quiet people up and loud people down, so everyone sounds about as loud. It only changes their voice, never the silence between their words. Each person's own volume still applies on top.",
            &mut self.prefs.audio.level_voices,
        );
        controls::switch_row(
            ui,
            "clean-incoming",
            "Clean up what I hear",
            "Removes background noise, music and keyboard sounds from other people's voices, for people who send without noise suppression. You hear everyone about 70 ms later, and it uses more of this PC's processor.",
            &mut self.prefs.audio.clean_incoming,
        );
    }

    fn ptt_control(&mut self, ui: &mut egui::Ui) {
        controls::section_heading(
            ui,
            "Push-to-talk key",
            "Used when Input Mode is set to Push to talk. Hold it to speak, even with Relay in the background.",
        );
        egui::ComboBox::from_id_source("settings-ptt-key")
            .width(ui.available_width().min(300.0))
            .selected_text(ptt_key_name(self.prefs.ptt_key))
            .show_ui(ui, |ui| {
                for (key, label) in [
                    (0xA4, "Left Alt"),
                    (0xA2, "Left Ctrl"),
                    (0x56, "V"),
                    (0x20, "Space"),
                    (0x05, "Mouse button 4"),
                    (0x06, "Mouse button 5"),
                ] {
                    ui.selectable_value(&mut self.prefs.ptt_key, key, label);
                }
            });
        ui.add_space(8.0);
        ui.scope(|ui| {
            ui.spacing_mut().slider_width = (ui.available_width() - 160.0).max(40.0);
            ui.add(
                egui::Slider::new(
                    &mut self.prefs.audio.push_to_talk_release_ms,
                    0..=crate::voice_gate::MAX_PTT_RELEASE_MS,
                )
                .step_by(10.0)
                .suffix(" ms")
                .text("Release delay"),
            );
        });
        controls::description(
            ui,
            "Keep the microphone open after releasing push-to-talk, so the end of your last word is not cut off.",
        );
    }

    /// Measured output of a live camera or screen share next to its options.
    fn sending_now(&self, ui: &mut egui::Ui, camera: bool) {
        #[cfg(feature = "native-rtc")]
        if let Some(d) = self.rtc.as_ref().and_then(|rtc| rtc.source_diagnostics(camera)) {
            let Some(sent) = d.sent else { return };
            let chosen = d.sent_options.unwrap_or(if camera { self.prefs.camera_options } else { self.prefs.screen_options });
            ui.label(RichText::new(format!("Now: {}", sent.summary(chosen, (d.actual_width, d.actual_height)))).color(c_text()));
            controls::description(ui, "Changes below apply the next time you start this source.");
        }
        #[cfg(not(feature = "native-rtc"))]
        let _ = (ui, camera);
    }

    fn video_page(&mut self, ui: &mut egui::Ui) {
        controls::section_heading(
            ui,
            "Camera",
            "Choose a camera and check it before publishing video.",
        );
        let previous_source = self.camera_source.clone();
        source_combo(
            ui,
            "CAMERA",
            "settings-camera",
            &mut self.camera_source,
            &self.inventory.cameras,
        );
        if previous_source != self.camera_source {
            self.stop_source_preview();
        }
        #[cfg(feature = "native-rtc")]
        let active = self
            .source_preview
            .as_ref()
            .is_some_and(|preview| preview.camera);
        #[cfg(not(feature = "native-rtc"))]
        let active = false;
        let mut toggle = false;
        #[cfg(feature = "native-rtc")]
        if let Some(preview) = self.source_preview.as_ref().filter(|preview| preview.camera) {
            preview.show(ui);
        }
        if !active {
            // Discord's empty stage: the button to try the camera sits inside it.
            let width = ui.available_width();
            egui::Frame::none()
                .fill(c_rail())
                .rounding(8.0)
                .show(ui, |ui| {
                    ui.set_min_size(egui::vec2(width, (width * 9.0 / 16.0).min(300.0)));
                    ui.vertical_centered(|ui| {
                        ui.add_space(((width * 9.0 / 16.0).min(300.0) - 110.0).max(12.0) / 2.0);
                        ui.label(RichText::new(if self.inventory.cameras.is_empty() {
                            "No camera found"
                        } else {
                            "Check your camera"
                        })
                        .size(font_size(18.0))
                        .color(c_text()));
                        controls::description(ui, if self.inventory.cameras.is_empty() {
                            "Plug in a camera; Relay finds it by itself."
                        } else {
                            "Your camera turns on only while you test it here or share it in a call."
                        });
                        ui.add_space(8.0);
                        if cfg!(feature = "native-rtc")
                            && ui
                                .add_enabled(self.camera_source.is_some(), primary("Test video"))
                                .clicked()
                        {
                            toggle = true;
                        }
                    });
                });
        } else if ui.add(secondary("Stop video")).clicked() {
            toggle = true;
        }
        #[cfg(feature = "native-rtc")]
        {
            if toggle {
                if active {
                    self.stop_source_preview();
                } else if let Some(source) = self
                    .inventory
                    .cameras
                    .iter()
                    .find(|source| Some(&source.id) == self.camera_source.as_ref())
                    .cloned()
                {
                    self.stop_source_preview();
                    match source_preview::SourcePreview::new(source, true) {
                        Ok(preview) => self.source_preview = Some(preview),
                        Err(error) => self.error = Some(error),
                    }
                }
            }
        }
        controls::section_heading(
            ui,
            "Camera Quality",
            "Resolution and frame rate for your next camera session.",
        );
        self.sending_now(ui, true);
        capture_options_ui(
            ui,
            "settings-camera-quality",
            &mut self.prefs.camera_options,
            cfg!(feature = "native-rtc"),
        );
        controls::divider(ui);
        controls::section_heading(
            ui,
            "Screen Share",
            "Choose a display or application window each time you go live.",
        );
        self.sending_now(ui, false);
        capture_options_ui(
            ui,
            "settings-screen-quality",
            &mut self.prefs.screen_options,
            cfg!(feature = "native-rtc"),
        );
        controls::switch_row(ui,"default-app-audio","Share Application Audio","Include the selected window's process audio when screen sharing. You can change this in the share picker.",&mut self.prefs.screen_options.application_audio);
        controls::switch_row(ui,"screen-layered","Help Viewers on Slow Connections","Sends your screen as one layered VP9 stream. Viewers whose connection cannot keep up get a half-size or lower frame rate picture instead of a frozen one, and everyone else keeps full quality. Uses the software encoder, which takes more processor time than hardware encoding. Restart sharing to apply.",&mut self.prefs.screen_options.layered_screen);
        controls::divider(ui);
        egui::CollapsingHeader::new("Advanced video encoding").id_source("video-encoding-options").show(ui, |ui| {
        controls::section_heading(
            ui,
            "Video Encoding",
            "Select automatic hardware acceleration or a software encoder.",
        );
        codec_options_ui(
            ui,
            "settings-screen-codec",
            "SCREEN SHARE ENCODER",
            &mut self.prefs.screen_options.codec,
        );
        codec_options_ui(
            ui,
            "settings-camera-codec",
            "CAMERA ENCODER",
            &mut self.prefs.camera_options.codec,
        );
        controls::description(ui,"Automatic tries hardware H.264 and can fall back to software VP8. Target frame rates depend on your device and connection. Restart sharing to apply changes.");
        });
        if ui.small_button("Refresh cameras and screens").clicked() {
            self.refresh_devices();
        }
        for warning in &self.inventory.warnings {
            ui.label(RichText::new(warning).color(c_bad()));
        }
    }

    fn debug_page(&mut self, ui: &mut egui::Ui) {
        controls::section_heading(
            ui,
            "Connection Diagnostics",
            "Check your current call before changing any settings. Manual tuning is below.",
        );
        if let Some(media) = self.media.as_ref().filter(|media| media.is_active()) {
            let stats = media.network_stats();
            self.connection_path_details(ui);
            ui.label(format!(
                "Packets sent: {}   Received: {}",
                stats.sent_packets, stats.received_packets
            ));
            ui.label(format!(
                "Rejected: {}   Input drops: {}   Playback drops: {}",
                stats.rejected_packets, stats.dropped_capture_frames, stats.dropped_playback_frames
            ));
            ui.label(format!(
                "Late frames: {}   Reordered: {}   Concealed: {}",
                stats.late_voice_frames, stats.reordered_voice_frames, stats.concealed_voice_frames
            ));
            ui.label(
                stats
                    .receive_target_ms
                    .map(|ms| format!("Highest current receive target: {ms} ms"))
                    .unwrap_or_else(|| "Receive target: waiting for a speaker".into()),
            );
            ui.label(format!(
                "Automatic adjustment: {} held frames · {} quiet intervals omitted",
                stats.adaptive_held_frames, stats.adaptive_quiet_skips
            ));
            for (label, timing) in [
                ("Microphone", stats.input_timing),
                ("Speakers", stats.output_timing),
            ] {
                if let Some(timing) = timing {
                    let queued = timing.queued_ms.map_or(String::new(), |ms| format!(", {ms:.2} ms of it kept filled"));
                    ui.label(format!("{label}: {:.2} ms shared audio period (default {:.2} ms); device buffer {:.2} ms{queued}", timing.period_ms, timing.default_period_ms, timing.buffer_ms));
                } else {
                    ui.label(format!(
                        "{label}: compatibility audio driver; device timing unavailable"
                    ));
                }
            }
            controls::description(ui, "An audio period is the driver's processing interval. Buffer capacity and the settings estimate do not measure complete mouth-to-ear delay.");
            controls::description(ui, "Direct routing uses fresh server permission checks and switches back after missed probes. Connection RTT is separate from the settings delay estimate.");
            controls::description(
                ui,
                if stats.tcp_active {
                    "Voice connected through TCP fallback. UDP recovery probes continue."
                } else if stats.udp_reachable {
                    "UDP reachable"
                } else if stats.udp_recovery_remaining_ms.is_some() {
                    "Voice is reconnecting. Disconnecting cancels recovery. If the connection does not return, join the room again."
                } else if stats.udp_probe_timed_out {
                    "UDP probe timed out. Check the host and firewall."
                } else {
                    "UDP status pending."
                },
            );
        } else {
            controls::description(
                ui,
                "Join a voice channel to see live connection diagnostics.",
            );
        }
        controls::description(
            ui,
            "Relay RTT excludes microphone capture, encoding and playback delay.",
        );
        #[cfg(feature = "native-rtc")]
        if let Some(rtc) = &self.rtc {
            ui.label(format!("Decoded video frames: {}", rtc.decoded_frames()));
            ui.label(if rtc.is_application_audio_active() {
                "Application audio: publishing"
            } else {
                "Application audio: off"
            });
            for (label, camera) in [("Screen", false), ("Camera", true)] {
                if let Some(d) = rtc.source_diagnostics(camera) {
                    ui.label(format!(
                        "{label}: {} × {} · capture {:.1} / {} fps · {}",
                        d.actual_width,
                        d.actual_height,
                        d.delivered_fps,
                        d.target_fps,
                        d.video_codec
                    ));
                    let chosen = d.sent_options.unwrap_or(if camera { self.prefs.camera_options } else { self.prefs.screen_options });
                    ui.label(match d.sent {
                        Some(sent) => sent.summary(chosen, (d.actual_width, d.actual_height)),
                        None => "Sending: waiting for recent RTC samples".into(),
                    }).on_hover_text("Encoded size and frame rate reported by RTC for this publication, compared with your choice. Viewers may receive less if their own connection is slower.");
                    ui.label(match d.outbound_mbps {
                        Some(rate) => format!("Measured video upload: {rate:.2} Mbps"),
                        None => "Measured video upload: waiting for recent RTC samples".into(),
                    }).on_hover_text("Approximate video RTP payload sent over the recent sampling interval, including retransmissions. Excludes headers, voice and application audio. This is measured traffic, separate from the selected bandwidth limit; it does not measure what viewers receive.");
                    controls::description(ui, &d.source);
                    if let Some(adaptation) = &d.adaptive_output {
                        controls::description(ui, adaptation);
                        ui.label(format!("RTC quality samples: {}", d.adaptive_samples));
                    }
                }
            }
        }
        for (label, capture) in [("Screen", &self.screen), ("Camera", &self.camera)] {
            if let Some(capture) = capture {
                let d = capture.diagnostics();
                ui.label(format!(
                    "{label}: {} × {} · {:.1} / {} fps · {}",
                    d.actual_width, d.actual_height, d.delivered_fps, d.target_fps, d.video_codec
                ));
                controls::description(ui, &d.source);
            }
        }
        controls::divider(ui);
        egui::CollapsingHeader::new("Manual voice tuning").id_source("voice-manual-tuning").show(ui, |ui| {
        controls::section_heading(
            ui,
            "Advanced Voice Settings",
            "Tune quality and buffering for your connection.",
        );
        ui.spacing_mut().slider_width = (ui.available_width() - 140.0).max(40.0);
        controls::nav_group(ui, "BITRATE");
        ui.add(
            egui::Slider::new(&mut self.prefs.audio.bitrate_kbps, 16..=128)
                .step_by(16.0)
                .suffix(" kbps"),
        );
        controls::nav_group(ui, "RECEIVE BUFFER");
        ui.add_enabled(
            !self.prefs.audio.adaptive_jitter,
            egui::Slider::new(&mut self.prefs.audio.jitter_ms, 5..=120)
                .step_by(5.0)
                .suffix(" ms"),
        );
        controls::description(
            ui,
            if self.prefs.audio.adaptive_jitter {
                "Automatic receive buffering is enabled. Choose a manual profile on the Voice tab to set a fixed target."
            } else {
                "A smaller receive buffer reduces delay; a larger buffer tolerates uneven packet arrival."
            },
        );
        controls::nav_group(ui, "VOICE ACTIVITY HOLD");
        ui.add(
            egui::Slider::new(&mut self.prefs.audio.activation_hold_ms, 0..=1000)
                .step_by(50.0)
                .suffix(" ms"),
        );
        #[cfg(feature = "native-rtc")]
        controls::nav_group(ui, "ECHO DELAY");
        #[cfg(feature = "native-rtc")]
        ui.add_enabled(
            self.prefs.audio.echo_cancellation,
            egui::Slider::new(&mut self.prefs.audio.echo_delay_ms, 0..=250).suffix(" ms"),
        );
        });
        controls::divider(ui);
        if ui
            .add(secondary("Reset voice and video settings"))
            .clicked()
        {
            self.prefs.audio = AudioSettings::default();
            self.prefs.screen_options = CaptureOptions::default();
            self.prefs.camera_options = CaptureOptions::default();
            self.defer_preferences();
        }
    }

    fn appearance_page(&mut self, ui: &mut egui::Ui) {
        controls::page_heading(ui, crate::i18n::tr("appearance-title"), crate::i18n::tr("appearance-intro"));
        controls::section_heading(
            ui,
            crate::i18n::tr("appearance-theme"),
            crate::i18n::tr("appearance-theme-body"),
        );
        let columns = ((ui.available_width() + 8.0) / 106.0)
            .floor()
            .clamp(1.0, 5.0) as usize;
        egui::Grid::new("settings-theme-grid")
            .num_columns(columns)
            .min_col_width(98.0)
            .max_col_width(98.0)
            .spacing(Vec2::new(8.0, 8.0))
            .show(ui, |ui| {
                for (index, (theme, label)) in [
                    (Theme::Dark, crate::i18n::tr("theme-dark")),
                    (Theme::Onyx, crate::i18n::tr("theme-onyx")),
                    (Theme::Ash, crate::i18n::tr("theme-ash")),
                    (Theme::Light, crate::i18n::tr("theme-light")),
                    (Theme::System, crate::i18n::tr("theme-system")),
                ]
                .into_iter()
                .enumerate()
                {
                    let colors = crate::appearance::palette(theme);
                    let selected = self.prefs.appearance.theme == theme;
                    egui::Frame::none()
                        .fill(c_panel())
                        .rounding(6.0)
                        .inner_margin(Margin::same(8.0))
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                let (rect, response) =
                                    ui.allocate_exact_size(Vec2::new(82.0, 64.0), Sense::click());
                                ui.painter().rect_filled(rect, 4.0, colors.bg);
                                ui.painter().rect_filled(
                                    Rect::from_min_size(rect.min, Vec2::new(24.0, 64.0)),
                                    4.0,
                                    colors.panel,
                                );
                                ui.painter().rect_filled(
                                    Rect::from_min_size(
                                        rect.min + Vec2::new(30.0, 12.0),
                                        Vec2::new(42.0, 6.0),
                                    ),
                                    3.0,
                                    colors.text,
                                );
                                ui.painter().rect_filled(
                                    Rect::from_min_size(
                                        rect.min + Vec2::new(30.0, 26.0),
                                        Vec2::new(34.0, 4.0),
                                    ),
                                    2.0,
                                    colors.muted,
                                );
                                ui.painter().rect_stroke(
                                    rect,
                                    4.0,
                                    Stroke::new(
                                        if selected { 3.0_f32 } else { 1.0_f32 },
                                        if selected { c_accent() } else { c_line() },
                                    ),
                                );
                                if response.clicked() {
                                    self.prefs.appearance.theme = theme;
                                }
                                response.widget_info(|| {
                                    egui::WidgetInfo::labeled(
                                        egui::WidgetType::SelectableLabel,
                                        label,
                                    )
                                });
                                if ui
                                    .selectable_label(selected, label)
                                    .on_hover_text(if theme == Theme::System {
                                        crate::i18n::tr("theme-system-tooltip")
                                    } else {
                                        label
                                    })
                                    .clicked()
                                {
                                    self.prefs.appearance.theme = theme;
                                }
                            });
                        });
                    if (index + 1) % columns == 0 {
                        ui.end_row();
                    }
                }
            });
        controls::divider(ui);
        controls::section_heading(
            ui,
            crate::i18n::tr("appearance-display"),
            crate::i18n::tr("appearance-display-body"),
        );
        controls::radio_value(
            ui,
            "density-cozy",
            &mut self.compact,
            false,
            crate::i18n::tr("density-cozy"),
            crate::i18n::tr("density-cozy-body"),
        );
        controls::radio_value(
            ui,
            "density-compact",
            &mut self.compact,
            true,
            crate::i18n::tr("density-compact"),
            crate::i18n::tr("density-compact-body"),
        );
        controls::slider_f32(
            ui,
            "font-scale",
            crate::i18n::tr("font-scale"),
            crate::i18n::tr("font-scale-body"),
            &mut self.prefs.appearance.font_scale,
            0.85..=1.4,
            "×",
        );
        controls::slider_f32(
            ui,
            "message-spacing",
            crate::i18n::tr("message-spacing"),
            crate::i18n::tr("message-spacing-body"),
            &mut self.prefs.appearance.message_spacing,
            0.0..=24.0,
            " px",
        );
        controls::slider_f32(
            ui,
            "interface-zoom",
            crate::i18n::tr("zoom-level"),
            crate::i18n::tr("zoom-level-body"),
            &mut self.ui_scale,
            0.85..=1.4,
            "×",
        );
        controls::divider(ui);
        controls::section_heading(
            ui,
            crate::i18n::tr("appearance-preview"),
            crate::i18n::tr("appearance-preview-body"),
        );
        egui::Frame::none()
            .fill(c_panel())
            .rounding(6.0)
            .inner_margin(Margin::same(16.0))
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    if !self.compact {
                        avatar(ui, "Mira", 36.0, false);
                    }
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Mira").strong());
                            ui.label(
                                RichText::new(crate::i18n::tr("preview-time"))
                                    .size(font_size(11.0))
                                    .color(c_muted()),
                            );
                        });
                        ui.label(
                            RichText::new(crate::i18n::tr("preview-message-one")).size(font_size(15.0)),
                        );
                        ui.add_space(self.prefs.appearance.message_spacing);
                        ui.label(RichText::new("Alex").strong());
                        ui.label(
                            RichText::new(crate::i18n::tr("preview-message-two"))
                                .size(font_size(15.0)),
                        );
                    });
                });
            });
        controls::divider(ui);
        controls::section_heading(ui, crate::i18n::tr("chatbox-heading"), crate::i18n::tr("chatbox-body"));
        controls::switch_row(
            ui,
            "convert-emoji-shortcodes",
            crate::i18n::tr("emoji-convert"),
            crate::i18n::tr("emoji-convert-body"),
            &mut self.prefs.appearance.convert_emoji_shortcodes,
        );
        controls::switch_row(
            ui,
            "emoji-suggestions",
            crate::i18n::tr("emoji-suggest"),
            crate::i18n::tr("emoji-suggest-body"),
            &mut self.prefs.appearance.emoji_suggestions,
        );
        controls::switch_row(
            ui,
            "mention-suggestions",
            crate::i18n::tr("mention-suggest"),
            crate::i18n::tr("mention-suggest-body"),
            &mut self.prefs.appearance.mention_suggestions,
        );
        controls::switch_row(
            ui,
            "show-send-button",
            crate::i18n::tr("send-button"),
            crate::i18n::tr("send-button-body"),
            &mut self.prefs.appearance.show_send_button,
        );
    }

    fn accessibility_page(&mut self, ui: &mut egui::Ui) {
        controls::page_heading(
            ui,
            crate::i18n::tr("a11y-heading"),
            crate::i18n::tr("a11y-body"),
        );
        controls::switch_row(
            ui,
            "reduced-motion",
            crate::i18n::tr("reduced-motion"),
            crate::i18n::tr("reduced-motion-body"),
            &mut self.prefs.reduced_motion,
        );
        controls::switch_row(
            ui,
            "gif-autoplay",
            crate::i18n::tr("gif-autoplay"),
            crate::i18n::tr("gif-autoplay-body"),
            &mut self.prefs.appearance.gif_autoplay,
        );
        controls::divider(ui);
        controls::slider_f32(
            ui,
            "accessible-font-scale",
            crate::i18n::tr("text-size"),
            crate::i18n::tr("text-size-body"),
            &mut self.prefs.appearance.font_scale,
            0.85..=1.4,
            "×",
        );
        controls::section_heading(ui,crate::i18n::tr("keyboard-nav"),crate::i18n::tr("keyboard-nav-body"));
        if ui.add(secondary(crate::i18n::tr("view-keybinds"))).clicked() {
            self.settings_tab = SettingsTab::Keybinds;
        }
    }

    fn notifications_page(&mut self, ui: &mut egui::Ui) {
        controls::page_heading(ui, crate::i18n::tr("notif-title"), crate::i18n::tr("notif-intro"));
        controls::switch_row(
            ui,
            "desktop-notifications",
            crate::i18n::tr("notif-desktop"),
            crate::i18n::tr("notif-desktop-body"),
            &mut self.prefs.notifications,
        );
        ui.add_enabled_ui(self.prefs.notifications, |ui| {
            controls::switch_row(
                ui,
                "mention-notifications",
                crate::i18n::tr("notif-mentions"),
                crate::i18n::tr("notif-mentions-body"),
                &mut self.prefs.mentions_only,
            );
            controls::switch_row(
                ui,
                "notification-previews",
                crate::i18n::tr("notif-previews"),
                crate::i18n::tr("notif-previews-body"),
                &mut self.prefs.notification_previews,
            );
        });
        self.taskbar_badge_setting(ui);
        controls::divider(ui);
        controls::section_heading(
            ui,
            crate::i18n::tr("notif-sounds"),
            crate::i18n::tr("notif-sounds-body"),
        );
        if ui.add(secondary(crate::i18n::tr("notif-customize-sounds"))).clicked() {
            self.settings_tab = SettingsTab::Sounds;
        }
        controls::divider(ui);
        self.join_sound_settings_ui(ui);
        controls::divider(ui);
        self.notification_scopes_ui(ui);
    }

    fn keybinds_page(&mut self, ui: &mut egui::Ui) {
        controls::page_heading(
            ui,
            "Keybinds",
            "Keep the controls you use most close at hand.",
        );
        self.ptt_control(ui);
        controls::divider(ui);
        controls::section_heading(
            ui,
            "Keyboard Shortcuts",
            "Built-in shortcuts for conversations, voice and settings.",
        );
        self.shortcut_list(ui);
    }

    fn advanced_page(&mut self, ui: &mut egui::Ui) {
        controls::page_heading(
            ui,
            "Advanced",
            "Local preferences and connection information.",
        );
        #[cfg(windows)]
        {
            controls::section_heading(
                ui,
                "Window behavior",
                "Choose when Relay starts and what happens when you close it.",
            );
            if let Some((mut enabled, error)) = crate::startup::status() {
                let before = enabled;
                controls::switch_row(ui, "start-with-windows", "Start Relay with Windows",
                    "Start quietly in the notification area when you sign in to this PC.", &mut enabled);
                if before != enabled { crate::startup::set_enabled(enabled); }
                if let Some(error) = error { controls::description(ui, &error); }
            }
            let before = self.prefs.close_to_tray;
            controls::switch_row(ui, "close-to-tray", "Keep Relay running in the background",
                "The close button hides Relay in the notification area (hidden icons). Calls and hosted servers keep running. Right-click its icon and choose Quit Relay to stop everything.",
                &mut self.prefs.close_to_tray);
            if before != self.prefs.close_to_tray {
                self.defer_preferences();
            }
            if !self.tray.as_ref().is_some_and(|tray| tray.available()) {
                controls::description(ui, "The notification-area icon is unavailable. Closing the window will quit Relay.");
            }
            controls::description(ui, "When you quit, the window disappears immediately while your servers finish shutting down in the background.");
            controls::divider(ui);
        }
        let in_call = self.voice_channel.is_some()
            || self.audio_connecting
            || self.joining_voice.is_some()
            || self.private_calls.intent.is_some()
            || self.call_switch_pending()
            || self.rtc_request.is_some();
        self.update_ui.show(
            ui,
            in_call,
            self.own_local_server,
            self.busy
                || self.external_invitation.is_pending()
                || !self.pending_sends.is_empty()
                || self.network.update_busy(),
        );
        if ui
            .checkbox(
                &mut self.prefs.automatic_update_checks,
                "Automatically check for updates",
            )
            .changed()
        {
            self.defer_preferences();
        }
        controls::description(ui, "Check after startup and every six hours. An installed copy then downloads and verifies a new version by itself and restarts after two minutes without use, never during a call or with an unsent message. Later or Cancel stops this until Relay starts again; Update and restart installs at once.");
        controls::divider(ui);
        ui.collapsing("GIF search and previews", |ui| {
        controls::section_heading(
            ui,
            "Online GIFs",
            "Search uses GIPHY. GIFs from your PC work without an online provider.",
        );
        if ui
            .checkbox(
                &mut self.prefs.online_gif_previews,
                "Show online GIF previews",
            )
            .changed()
        {
            self.defer_preferences();
        }
        self.online_gif_setup(ui);
        controls::section_heading(
            ui,
            "Link Previews",
            "Communities that turn this on fetch a title and picture for links, so your PC never contacts the site.",
        );
        if ui
            .checkbox(&mut self.prefs.host_link_previews, "Show link previews from communities")
            .changed()
        {
            self.defer_preferences();
        }
        });
        controls::divider(ui);
        ui.collapsing("Storage on this PC", |ui| self.data_location_ui.show(ui));
        controls::description(ui, "Choose where Relay stores messages, settings and hosted servers on this PC.");
        controls::divider(ui);
        ui.collapsing("Voice on a local network (LAN)", |ui| self.lan_profile_section(ui));
        controls::divider(ui);
        ui.collapsing("Reset appearance", |ui| {
        controls::section_heading(
            ui,
            "Local Preferences",
            "Appearance, saved community addresses and optional drafts stay on this PC.",
        );
        if ui.add(secondary("Reset appearance settings")).clicked() {
            self.prefs.appearance = AppearanceSettings::default();
            self.ui_scale = 1.0;
            self.compact = false;
            self.prefs.reduced_motion = false;
        }
        controls::description(
            ui,
            "This resets themes, text sizes, message layout and motion preferences.",
        );
        });
        controls::divider(ui);
        ui.collapsing("About Relay and licenses", |ui| {
        controls::section_heading(
            ui,
            "About Relay",
            "A native Rust desktop app with self-hosted communities.",
        );
        ui.label(crate::build_metadata::current().label());
        ui.collapsing("Build details", |ui| {
            ui.add(egui::Label::new(crate::build_metadata::current().details()).wrap(true));
            if ui.add(secondary("Copy build information")).clicked() {
                let text = crate::build_metadata::current().json().to_string();
                ui.output_mut(|output| output.copied_text = text);
            }
        });
        ui.hyperlink_to(
            "Emoji artwork: Twemoji (CC BY 4.0)",
            "https://github.com/jdecked/twemoji",
        );
        controls::description(ui, "Twemoji by Twitter and contributors / jdecked. Artwork resized and packed for Relay. Unicode 17 data; emoji shortcodes by iamcal/emoji-data (MIT).");
        ui.hyperlink_to(
            "Relay source code: GNU AGPL v3 (AGPL-3.0-or-later)",
            "https://github.com/TheBengine/Relay",
        );
        controls::description(ui, self.shown_address(&self.login.url));
        controls::divider(ui);
        });
        controls::divider(ui);
        if ui.add(secondary("Open server settings")).clicked() {
            self.settings_tab = SettingsTab::Server;
        }
    }
}

pub(super) fn percent_slider(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
) {
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        controls::nav_group(ui, label);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(format!("{:.0}%", *value * 100.0)).color(c_muted()));
        });
    });
    ui.spacing_mut().slider_width = ui.available_width().max(40.0);
    ui.add(egui::Slider::new(value, range).show_value(false));
    ui.add_space(8.0);
}

/// An unavailable explicit choice is explained without overwriting it.
fn unavailable_choice_saved(
    prefs: &crate::route_choice::ConnectionPrefs,
    capabilities: crate::route_choice::Capabilities,
) -> bool {
    prefs.mode == crate::route_choice::ConnectionMode::Iroh && !capabilities.iroh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_button_stays_inside_viewport_when_page_content_overflows() {
        let context = egui::Context::default();
        configure(&context);
        for width in [626.0, 940.0, 1384.0, 1920.0] {
            let screen = Rect::from_min_size(Pos2::new(0.0, 32.0), Vec2::new(width, 600.0));
            let _ = context.run(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.allocate_space(Vec2::new(width + 300.0, 50.0));
                    ui.allocate_ui_at_rect(settings_close_rect(screen), |ui| {
                        ui.vertical_centered(|ui| {
                            let button = icon_button_sized(ui, 32.0, Icon::Close, false, "Close");
                            assert!(screen.contains_rect(button.rect));
                        });
                    });
                });
            });
        }
    }

    #[test]
    fn changing_sensitivity_readings_never_moves_the_next_control() {
        let context = egui::Context::default();
        configure(&context);
        for width in [280.0, 360.0, 700.0] {
            let mut baseline = None;
            for (level, threshold, live, muted, transmitting) in [
                (-80.0, None, false, false, false),
                (-80.0, Some(-60.0), true, false, false),
                (-9.0, Some(-20.0), true, false, true),
                (-35.0, Some(-6.0), true, true, false),
            ] {
                let _ = context.run(egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 420.0))),
                    ..Default::default()
                }, |context| {
                    egui::CentralPanel::default().show(context, |ui| {
                        sensitivity_readout(ui, level, threshold, live, muted, transmitting);
                        let next = ui.button("Next setting").rect;
                        assert!(context.screen_rect().contains_rect(next));
                        if let Some(top) = baseline {
                            assert_eq!(next.top(), top, "live meter changed the layout height");
                        } else {
                            baseline = Some(next.top());
                        }
                    });
                });
            }
        }
    }

    #[test]
    fn bluetooth_hint_renders_for_a_selected_or_default_wireless_device() {
        let context = egui::Context::default();
        configure(&context);
        let devices = crate::audio_settings::AudioDevices {
            bluetooth: ["Wireless headset".to_owned()].into_iter().collect(),
            default_output: Some("Wireless headset".into()),
            ..Default::default()
        };
        let result = context.run(egui::RawInput::default(), |context| {
            egui::CentralPanel::default().show(context, |ui| {
                bluetooth_hint(ui, &devices, &AudioSettings::default())
            });
        });
        assert!(result.shapes.iter().any(|s| matches!(&s.shape, egui::epaint::Shape::Text(t) if t.galley.text().contains("Bluetooth can add"))));
    }

    #[test]
    fn pinned_delay_counter_wraps_and_stays_below_the_scrolling_settings() {
        let context = egui::Context::default();
        configure(&context);
        let applied = AudioSettings::default();
        let draft = AudioSettings {
            adaptive_jitter: true,
            packet_ms: 5,
            ..applied.clone()
        };
        for width in [700.0, 360.0, 280.0] {
            // A bottom panel takes its height from the previous frame, so the
            // first frame after a width change may overflow; check settled frames.
            for frame in 0..4 {
                let settled = frame > 0;
                let _ = context.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 420.0))),
                        ..Default::default()
                    },
                    |context| {
                        egui::CentralPanel::default().show(context, |ui| {
                            let pinned = egui::TopBottomPanel::bottom("delay-test-pinned")
                                .show_inside(ui, |ui| {
                                    voice_delay_counter(ui, &draft, &applied, None)
                                });
                            if !settled {
                                return;
                            }
                            assert!(context.screen_rect().contains_rect(pinned.response.rect));
                            assert!(
                                pinned.response.rect.height() < 160.0,
                                "counter leaves no room for controls"
                            );
                            let page = page_scroll("delay-test-page", true).show(ui, |ui| {
                                for _ in 0..60 {
                                    ui.label("A voice setting");
                                }
                            });
                            assert!(page.inner_rect.bottom() <= pinned.response.rect.top());
                        });
                    },
                );
            }
        }
        assert!(SettingsTab::VoiceVideo.matches("delay"));
        assert!(SettingsTab::VoiceVideo.matches("latency"));
    }

    struct RenderedPage {
        id: egui::Id,
        offset: f32,
        inner: Rect,
        action: Rect,
    }

    fn render_page(
        context: &egui::Context,
        capture_bottom: bool,
        width: f32,
        height: f32,
        rows: usize,
    ) -> RenderedPage {
        let mut page = None;
        let _ = context.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, height))),
                ..Default::default()
            },
            |context| {
                egui::CentralPanel::default().show(context, |ui| {
                    let rendered = page_scroll("settings-scroll-regression", capture_bottom)
                        .show(ui, |ui| {
                            for index in 0..rows {
                                ui.add(
                                    egui::Label::new(format!(
                                        "Setting {index}: a description that wraps when the settings column becomes narrow."
                                    ))
                                    .wrap(true),
                                );
                            }
                            let action = ui.button("Refresh cameras and screens").rect;
                            ui.add_space(32.0);
                            action
                        });
                    page = Some(RenderedPage {
                        id: rendered.id,
                        offset: rendered.state.offset.y,
                        inner: rendered.inner_rect,
                        action: rendered.inner,
                    });
                });
            },
        );
        page.unwrap()
    }

    #[test]
    fn capture_bottom_keeps_final_action_visible_after_content_and_window_resize() {
        let context = egui::Context::default();
        for (width, height, rows) in [
            (520.0, 300.0, 24),
            (330.0, 240.0, 24),
            (280.0, 190.0, 36),
            (420.0, 270.0, 16),
        ] {
            // Settle scrollbar geometry and wrapped text, as real capture frames do.
            for _ in 0..20 {
                render_page(&context, true, width, height, rows);
            }
            let page = render_page(&context, true, width, height, rows);
            assert!(
                page.offset > 0.0,
                "the page never reached its lower content"
            );
            assert!(
                page.inner.contains(page.action.center()),
                "final action {:?} is outside the visible page {:?}",
                page.action,
                page.inner,
            );
        }
    }

    #[test]
    fn ordinary_settings_page_starts_at_top_and_preserves_its_saved_offset() {
        let context = egui::Context::default();
        for _ in 0..20 {
            render_page(&context, false, 330.0, 240.0, 24);
        }
        let page = render_page(&context, false, 330.0, 240.0, 24);
        assert_eq!(page.offset, 0.0);
        assert!(!page.inner.contains(page.action.center()));

        let mut state = egui::scroll_area::State::load(&context, page.id).unwrap();
        state.offset.y = 120.0;
        state.store(&context, page.id);
        for _ in 0..3 {
            render_page(&context, false, 330.0, 240.0, 24);
        }
        let page = render_page(&context, false, 330.0, 240.0, 24);
        assert!((page.offset - 120.0).abs() < 0.01);
        assert!(!page.inner.contains(page.action.center()));
    }
}
