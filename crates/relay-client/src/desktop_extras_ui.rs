//! Language, spellcheck, streamer mode and the taskbar badge: their settings
//! pages and the per-frame work that keeps them current.
use super::*;
use crate::i18n::{self, tr, trf, Language};
use crate::settings_ui as controls;
use crate::streamer_mode::Mode;

impl RelayApp {
    /// Once per frame, before anything is drawn.
    pub(super) fn desktop_extras_tick(&mut self, _ctx: &egui::Context) {
        i18n::set_language(self.prefs.language);
        let was = self.streamer_active();
        self.streamer.tick(&self.prefs.streamer, Instant::now());
        if self.prefs.streamer.mode == Mode::Automatic {
            // Detection runs every few seconds even when nothing else repaints.
            _ctx.request_repaint_after(Duration::from_secs(5));
        }
        if was != self.streamer_active() {
            // Call notifications follow the new privacy at once.
            self.sync_call_alert_preferences();
        }
        #[cfg(windows)]
        {
            let count = if self.prefs.taskbar_badge {
                self.total_unread()
            } else {
                0
            };
            let badge = crate::taskbar_badge::Badge::for_count(count);
            let description = match count {
                0 => String::new(),
                1 => tr("badge-one-unread").to_owned(),
                n => trf("badge-unread", &[("count", &n)]),
            };
            if let Some(taskbar) = &mut self.taskbar {
                taskbar.show(badge, &description);
            }
        }
    }

    /// Unread messages in every saved community, direct messages included.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub(super) fn total_unread(&self) -> u64 {
        self.prefs
            .communities
            .iter()
            .map(|community| {
                if community.url == self.login.url {
                    self.bootstrap
                        .as_ref()
                        .map(|bootstrap| {
                            bootstrap.read_states.iter().map(|read| read.unread_count).sum()
                        })
                        .unwrap_or_default()
                } else {
                    self.community_reads
                        .get(&community.url)
                        .map(|reads| reads.iter().map(|read| read.unread_count).sum::<u64>())
                        .unwrap_or_default()
                }
            })
            .fold(0u64, u64::saturating_add)
    }

    pub(super) fn streamer_active(&self) -> bool {
        self.streamer.active(&self.prefs.streamer)
    }

    /// Message text in Windows notifications, unless streamer mode hides it.
    pub(super) fn notification_previews_shown(&self) -> bool {
        self.prefs.notification_previews
            && !(self.streamer_active() && self.prefs.streamer.hide_notification_content)
    }

    /// Hides names in notification titles while streaming.
    pub(super) fn notification_names_hidden(&self) -> bool {
        self.streamer_active() && self.prefs.streamer.hide_notification_content
    }

    /// A server address or invitation as it may be shown right now.
    pub(super) fn shown_address<'a>(&self, address: &'a str) -> &'a str {
        if self.streamer_active() && self.prefs.streamer.hide_addresses {
            crate::streamer_mode::masked()
        } else {
            address
        }
    }

    /// A small marker in the server rail while streamer mode is on; a click turns it off.
    pub(super) fn streamer_rail_marker(&mut self, ui: &mut egui::Ui) {
        if !self.streamer_active() {
            return;
        }
        let (rect, response) = ui.allocate_exact_size(Vec2::new(48.0, 22.0), Sense::click());
        ui.painter().rect_filled(rect, 11.0, c_bad());
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            tr("streamer-rail-badge"),
            FontId::proportional(font_size(10.0)),
            Color32::WHITE,
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, tr("streamer-rail-tooltip"))
        });
        let response = response.on_hover_text(match self.streamer.detected() {
            Some(program) => trf("streamer-rail-tooltip-auto", &[("program", &program)]),
            None => tr("streamer-rail-tooltip").to_owned(),
        });
        if response.clicked() {
            self.settings_open = true;
            self.settings_tab = SettingsTab::StreamerMode;
        }
        ui.add_space(8.0);
    }

    pub(super) fn language_page(&mut self, ui: &mut egui::Ui) {
        controls::page_heading(ui, tr("language-page-title"), tr("language-page-intro"));
        controls::section_heading(ui, tr("language-ui-heading"), tr("language-ui-body"));
        let before = self.prefs.language;
        let system = match Language::System.resolve() {
            i18n::Locale::English => tr("language-system-english"),
            i18n::Locale::Danish => tr("language-system-danish"),
        };
        controls::radio_value(
            ui,
            "language-system",
            &mut self.prefs.language,
            Language::System,
            tr("language-system"),
            system,
        );
        for (language, locale) in [
            (Language::English, i18n::Locale::English),
            (Language::Danish, i18n::Locale::Danish),
        ] {
            controls::radio_value(
                ui,
                ("language", locale.tag()),
                &mut self.prefs.language,
                language,
                locale.native_name(),
                "",
            );
        }
        if before != self.prefs.language {
            i18n::set_language(self.prefs.language);
            self.defer_preferences();
            ui.ctx().request_repaint();
        }
        controls::description(ui, tr("language-partial-note"));
        controls::divider(ui);

        controls::section_heading(ui, tr("spell-heading"), tr("spell-body"));
        let before = self.prefs.spellcheck.clone();
        controls::switch_row(
            ui,
            "spellcheck-enabled",
            tr("spell-enable"),
            tr("spell-enable-body"),
            &mut self.prefs.spellcheck.enabled,
        );
        ui.add_enabled_ui(self.prefs.spellcheck.enabled, |ui| {
            let available = self.spell.available_languages();
            if available.is_empty() {
                controls::description(ui, tr("spell-none-installed"));
                return;
            }
            let mut automatic = self.prefs.spellcheck.languages.is_empty();
            if controls::switch_row(
                ui,
                "spellcheck-automatic",
                tr("spell-automatic"),
                &trf(
                    "spell-automatic-body",
                    &[(
                        "languages",
                        &self.spell.wanted_languages(&crate::spellcheck::Settings::default()).join(", "),
                    )],
                ),
                &mut automatic,
            )
            .changed()
            {
                self.prefs.spellcheck.languages = if automatic {
                    Vec::new()
                } else {
                    self.spell.wanted_languages(&self.prefs.spellcheck)
                };
            }
            if !automatic {
                ui.label(RichText::new(tr("spell-pick-languages")).strong());
                for tag in available {
                    let mut on = self
                        .prefs
                        .spellcheck
                        .languages
                        .iter()
                        .any(|chosen| chosen.eq_ignore_ascii_case(&tag));
                    if ui.checkbox(&mut on, &tag).changed() {
                        if on {
                            self.prefs.spellcheck.languages.push(tag.clone());
                        } else {
                            self.prefs
                                .spellcheck
                                .languages
                                .retain(|chosen| !chosen.eq_ignore_ascii_case(&tag));
                        }
                    }
                }
                controls::description(ui, tr("spell-more-languages"));
            }
        });
        if before != self.prefs.spellcheck {
            self.defer_preferences();
        }
    }

    pub(super) fn streamer_page(&mut self, ui: &mut egui::Ui) {
        controls::page_heading(ui, tr("streamer-page-title"), tr("streamer-page-intro"));
        let before = self.prefs.streamer.clone();
        controls::radio_value(
            ui,
            "streamer-off",
            &mut self.prefs.streamer.mode,
            Mode::Off,
            tr("streamer-mode-off"),
            tr("streamer-mode-off-body"),
        );
        controls::radio_value(
            ui,
            "streamer-on",
            &mut self.prefs.streamer.mode,
            Mode::On,
            tr("streamer-mode-on"),
            tr("streamer-mode-on-body"),
        );
        controls::radio_value(
            ui,
            "streamer-automatic",
            &mut self.prefs.streamer.mode,
            Mode::Automatic,
            tr("streamer-mode-auto"),
            tr("streamer-mode-auto-body"),
        );
        if self.prefs.streamer.mode == Mode::Automatic {
            controls::description(
                ui,
                &match self.streamer.detected() {
                    Some(program) => trf("streamer-status-detected", &[("program", &program)]),
                    None => tr("streamer-status-waiting").to_owned(),
                },
            );
        }
        controls::divider(ui);
        controls::section_heading(ui, tr("streamer-hide-heading"), tr("streamer-hide-body"));
        controls::switch_row(
            ui,
            "streamer-hide-addresses",
            tr("streamer-hide-addresses"),
            tr("streamer-hide-addresses-body"),
            &mut self.prefs.streamer.hide_addresses,
        );
        controls::switch_row(
            ui,
            "streamer-hide-notifications",
            tr("streamer-hide-notifications"),
            tr("streamer-hide-notifications-body"),
            &mut self.prefs.streamer.hide_notification_content,
        );
        if before != self.prefs.streamer {
            self.defer_preferences();
            self.sync_call_alert_preferences();
        }
    }

    /// The taskbar badge switch, shown on the Notifications page.
    pub(super) fn taskbar_badge_setting(&mut self, ui: &mut egui::Ui) {
        if controls::switch_row(
            ui,
            "taskbar-badge",
            tr("badge-setting"),
            tr("badge-setting-body"),
            &mut self.prefs.taskbar_badge,
        )
        .changed()
        {
            self.defer_preferences();
        }
    }
}
