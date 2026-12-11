// Live calls in Discord: one message per call, by webhook or bot. Included
// into admin_ui.rs next to discord_ui.rs.

/// What the host's live announcer is doing, in words an admin can act on.
fn live_status_text(status: &str) -> &'static str {
    match status {
        "idle" => "Ready · a message appears when someone joins the room",
        "live" => "Live · the message is in Discord now",
        "needs_webhook" => "Setup needed · paste the webhook URL below",
        "needs_bot" => "Setup needed · save the bot token on the host, and the Discord server ID and text channel ID below",
        "needs_permission" => "The bot needs View Channel and Send Messages in the Discord text channel",
        "wrong_channel" => "Choose a text channel in the configured Discord server",
        "webhook_gone" => "Discord says this webhook no longer exists · paste a new webhook URL",
        "connection_failed" => "Discord did not answer · Relay tries again at the next call",
        "message_removed" => "Someone removed the message in Discord · it comes back at the next call",
        "maybe_left" => "A message may be left in Discord · delete it there by hand",
        _ => "Live announcements are off",
    }
}

fn live_voice_text(status: &str) -> Option<&'static str> {
    match status {
        "ok" => Some("The Discord voice channel shows the live count"),
        "needs_permission" => Some("For the voice channel status the bot needs Manage Channels and Set Voice Channel Status"),
        "failed" => Some("Discord did not accept the voice channel status · the message still works"),
        _ => None,
    }
}

/// The current connection, when strangers on the internet could reach it.
fn live_link_prefill(origin: &str) -> Option<String> {
    let trimmed = origin.trim().trim_end_matches('/');
    relay_protocol::discord_live::public_address(trimmed).then(|| trimmed.to_owned())
}

/// Extra bot permissions the live announcer needs, on top of the old ones.
fn live_bot_permissions(live: Option<&relay_protocol::discord_live::DiscordLiveSettings>) -> u64 {
    use relay_protocol::discord_live::LiveCarrier;
    let Some(live) = live.filter(|l| l.carrier == LiveCarrier::Bot) else {
        return 0;
    };
    // View Channel, Send Messages; Manage Channels and Set Voice Channel Status.
    let mut bits = (1 << 10) | (1 << 11);
    if live.voice_status_channel_id.is_some() {
        bits |= (1 << 4) | (1 << 48);
    }
    bits
}

fn live_webhook_input(ui: &mut egui::Ui, url: &mut zeroize::Zeroizing<String>) {
    let mut output = egui::TextEdit::singleline(&mut **url)
        .id_source("discord-live-webhook")
        .password(true)
        .char_limit(400)
        .desired_width(ui.available_width())
        .hint_text(crate::app::hint("Paste the webhook URL from Discord"))
        .show(ui);
    // Same as the bot token: no plaintext undo history between frames.
    output.state.clear_undoer();
    output.state.store(ui.ctx(), output.response.id);
}

impl RelayApp {
    pub(super) fn discord_live_received(&mut self, key: &str, data: &Value) {
        if key != "discord-live" && key != "action:discord-live" {
            return;
        }
        if let Ok(view) =
            serde_json::from_value::<relay_protocol::discord_live::DiscordLiveView>(data.clone())
        {
            if key.starts_with("action:") || self.admin_ui.discord_live.is_none() {
                self.admin_ui.discord_live = Some((view.settings.clone(), view.settings));
            }
            self.admin_data.insert("discord-live".into(), data.clone());
        }
    }

    fn discord_live_ui(&mut self, ui: &mut egui::Ui, bootstrap: &Bootstrap) {
        use crate::settings_ui as controls;
        use relay_protocol::discord_live::{LiveCarrier, LiveLanguage};
        self.ensure_admin_data("discord-live", "/api/discord/live");
        controls::nav_group(ui, "LIVE CALLS IN DISCORD");
        controls::description(ui, "While someone is in the shared room, one message in a Discord channel says the call is live, with the number of people. It disappears a minute after the room is empty. Off by default; no names are shared.");
        let data = self
            .admin_data
            .get("discord-live")
            .cloned()
            .unwrap_or(Value::Null);
        let status = data["status"].as_str().unwrap_or("off");
        ui.label(RichText::new(live_status_text(status)).color(
            if status == "live" || status == "idle" {
                Color32::from_rgb(35, 165, 90)
            } else {
                c_muted()
            },
        ));
        if let Some(text) = live_voice_text(data["voice_status"].as_str().unwrap_or("off")) {
            controls::description(ui, text);
        }
        let pending = self
            .admin_requests
            .values()
            .any(|k| k == "discord-live" || k == "action:discord-live");
        let origin = self.command_origin().map(|o| o.url);
        let webhook_saved = data["webhook_saved"] == true;
        let mut webhook_action: Option<(AdminMethod, Value)> = None;
        let mut save = false;
        let Some((baseline, draft)) = self.admin_ui.discord_live.as_mut() else {
            ui.spinner();
            return;
        };
        ui.add_enabled_ui(!pending, |ui| {
            controls::nav_group(ui, "POST WITH");
            ui.horizontal_wrapped(|ui| {
                ui.radio_value(&mut draft.carrier, LiveCarrier::Off, "Off");
                ui.radio_value(&mut draft.carrier, LiveCarrier::Webhook, "Webhook (easiest)");
                ui.radio_value(&mut draft.carrier, LiveCarrier::Bot, "Discord bot");
            });
            match draft.carrier {
                LiveCarrier::Webhook => {
                    controls::description(ui, "In Discord: channel settings, Integrations, Webhooks, New Webhook, Copy Webhook URL. Anyone with this URL can post in that channel, so Relay keeps it on the host and never shows it again.");
                    controls::description(ui, if webhook_saved { "A webhook URL is saved on the host" } else { "No webhook URL saved" });
                    live_webhook_input(ui, &mut self.admin_ui.discord_webhook);
                    ui.horizontal_wrapped(|ui| {
                        let valid = relay_protocol::discord_live::webhook_url(&self.admin_ui.discord_webhook).is_some();
                        if ui.add_enabled(valid, primary("Save webhook URL")).clicked() {
                            let url = std::mem::take(&mut self.admin_ui.discord_webhook);
                            webhook_action = Some((AdminMethod::Put, json!({ "url": url.as_str() })));
                        }
                        if ui.add_enabled(webhook_saved, secondary("Remove webhook URL")).clicked() {
                            use zeroize::Zeroize;
                            self.admin_ui.discord_webhook.zeroize();
                            webhook_action = Some((AdminMethod::Delete, Value::Null));
                        }
                    });
                }
                LiveCarrier::Bot => controls::description(ui, "Uses the bot token saved on the host and the Discord server ID and text channel ID further down. Install the app again with the link below so it gets the rights to post."),
                LiveCarrier::Off => {}
            }
            controls::nav_group(ui, "SHARED VOICE ROOM");
            let selected = draft.room_id.as_deref().and_then(|id| bootstrap.channels.iter().find(|c| c.id == id)).map(|c| c.name.as_str()).unwrap_or("Choose a room");
            egui::ComboBox::from_id_source("discord-live-room").selected_text(selected).width(ui.available_width()).show_ui(ui, |ui| {
                ui.selectable_value(&mut draft.room_id, None, "None");
                for channel in bootstrap.channels.iter().filter(|c| c.kind == "voice" && c.visibility == "public" && c.voice_parent_id.is_none() && !bootstrap.conversations.iter().any(|t| t.channel_id == c.id)) {
                    ui.selectable_value(&mut draft.room_id, Some(channel.id.clone()), &channel.name);
                }
            });
            controls::nav_group(ui, "NAME OF THE CALL");
            ui.add_sized([ui.available_width(), 38.0], egui::TextEdit::singleline(&mut draft.label).char_limit(80).hint_text(crate::app::hint("e.g. Friday games")));
            controls::nav_group(ui, "EXTRA TEXT (OPTIONAL)");
            ui.add_sized([ui.available_width(), 72.0], egui::TextEdit::multiline(&mut draft.join_text).char_limit(700).hint_text(crate::app::hint("e.g. New here? Download Relay first.")));
            controls::nav_group(ui, "LANGUAGE IN DISCORD");
            ui.horizontal_wrapped(|ui| {
                ui.radio_value(&mut draft.language, LiveLanguage::En, "English");
                ui.radio_value(&mut draft.language, LiveLanguage::Da, "Dansk");
            });
            controls::divider(ui);
            ui.checkbox(&mut draft.link_enabled, "Add a “Join in Relay” link");
            if draft.link_enabled {
                controls::description(ui, "Everyone who can read that Discord channel can join this server while a call is live. Each call gets its own invitation for up to 25 people, which stops working 30 minutes after the call. People who join this way are trusted on first use, not marked Verified.");
                if draft.link_server.is_empty() {
                    if let Some(address) = origin.as_deref().and_then(live_link_prefill) {
                        draft.link_server = address;
                    }
                }
                controls::nav_group(ui, "SERVER ADDRESS IN THE LINK");
                ui.add_sized([ui.available_width(), 38.0], egui::TextEdit::singleline(&mut draft.link_server).char_limit(200).hint_text(crate::app::hint("https://relay.example.org")));
                if !relay_protocol::discord_live::public_address(draft.link_server.trim()) {
                    controls::description(ui, "Use an address people on the internet can reach. A home network, Tailscale or this-PC address does not work from Discord.");
                }
            }
            if draft.carrier == LiveCarrier::Bot {
                controls::divider(ui);
                controls::nav_group(ui, "DISCORD VOICE CHANNEL STATUS (OPTIONAL)");
                let mut channel = draft.voice_status_channel_id.clone().unwrap_or_default();
                ui.add(egui::TextEdit::singleline(&mut channel).char_limit(20).hint_text(crate::app::hint("Discord voice channel ID")));
                draft.voice_status_channel_id = (!channel.trim().is_empty()).then(|| channel.trim().to_owned());
                controls::description(ui, "Shows “🔴 Live on Relay · 3 people” under a Discord voice channel during the call. The bot then also needs Manage Channels.");
            }
        });
        if draft != baseline {
            if !draft.valid() {
                controls::description(ui, "Choose a room and a name for the call. With the link on, use a server address reachable from the internet. The voice channel ID is digits only.");
            }
            ui.horizontal_wrapped(|ui| {
                ui.label("You have unsaved changes.");
                if ui.add_enabled(!pending, secondary("Reset")).clicked() {
                    *draft = baseline.clone();
                }
                if ui
                    .add_enabled(!pending && draft.valid(), primary("Save changes"))
                    .clicked()
                {
                    save = true;
                }
            });
        }
        let body = save.then(|| json!(draft));
        if let Some(preview) = data["preview"].as_str() {
            controls::nav_group(ui, "PREVIEW");
            ui.add(egui::Label::new(preview).wrap(true));
        }
        if let Some(body) = body {
            self.admin_request(
                AdminMethod::Patch,
                "/api/discord/live".into(),
                body,
                "action:discord-live".into(),
            );
        }
        if let Some((method, body)) = webhook_action {
            self.admin_request(
                method,
                "/api/discord/live/webhook".into(),
                body,
                "action:discord-live".into(),
            );
        }
    }
}

#[cfg(test)]
mod discord_live_tests {
    use super::*;
    use relay_protocol::discord_live::{DiscordLiveSettings, LiveCarrier};

    #[test]
    fn every_live_status_has_its_own_explanation() {
        let all = [
            "off",
            "idle",
            "live",
            "needs_webhook",
            "needs_bot",
            "needs_permission",
            "wrong_channel",
            "webhook_gone",
            "connection_failed",
            "message_removed",
            "maybe_left",
        ];
        let texts: std::collections::BTreeSet<_> =
            all.iter().map(|s| live_status_text(s)).collect();
        assert_eq!(texts.len(), all.len(), "two statuses share one text");
        assert!(live_status_text("webhook_gone").contains("webhook"));
        assert!(live_status_text("maybe_left").contains("by hand"));
        assert_eq!(live_status_text("something new"), live_status_text("off"));
        assert_eq!(live_voice_text("off"), None);
        assert!(live_voice_text("needs_permission")
            .unwrap()
            .contains("Manage Channels"));
        assert!(live_voice_text("ok").is_some() && live_voice_text("failed").is_some());
    }

    #[test]
    fn only_an_internet_address_is_offered_for_the_link() {
        assert_eq!(
            live_link_prefill("https://relay.example.org/").as_deref(),
            Some("https://relay.example.org")
        );
        assert_eq!(
            live_link_prefill("http://203.0.113.5:4580").as_deref(),
            Some("http://203.0.113.5:4580")
        );
        for private in [
            "http://127.0.0.1:4580",
            "http://192.168.1.20:4580",
            "http://100.85.18.105:4580",
            "http://ben:4580",
        ] {
            assert_eq!(live_link_prefill(private), None, "{private}");
        }
    }

    #[test]
    fn the_bot_asks_for_message_rights_and_voice_rights_only_when_needed() {
        assert_eq!(live_bot_permissions(None), 0);
        let mut s = DiscordLiveSettings {
            carrier: LiveCarrier::Webhook,
            ..Default::default()
        };
        assert_eq!(
            live_bot_permissions(Some(&s)),
            0,
            "a webhook needs no bot rights"
        );
        s.voice_status_channel_id = Some("77777".into());
        assert_eq!(live_bot_permissions(Some(&s)), 0);
        s.carrier = LiveCarrier::Bot;
        assert_eq!(
            live_bot_permissions(Some(&s)),
            (1 << 10) | (1 << 11) | (1 << 4) | (1 << 48)
        );
        s.voice_status_channel_id = None;
        assert_eq!(live_bot_permissions(Some(&s)), (1 << 10) | (1 << 11));
    }

    #[test]
    fn the_install_link_includes_the_live_permissions() {
        let old = relay_protocol::discord::DiscordBridgeSettings {
            application_id: "123456789012345678".into(),
            guild_id: "223456789012345678".into(),
            ..Default::default()
        };
        let live = DiscordLiveSettings {
            carrier: LiveCarrier::Bot,
            ..Default::default()
        };
        let link = url::Url::parse(&discord_install_url(&old, true, Some(&live)).unwrap()).unwrap();
        let permissions: u64 = link
            .query_pairs()
            .find(|(k, _)| k == "permissions")
            .unwrap()
            .1
            .parse()
            .unwrap();
        assert_eq!(permissions, (1 << 10) | (1 << 11));
    }
}
