// Included by admin_ui.rs: host-side chat features (link previews, community
// search) and incoming webhooks. Both only work in open communities, because
// the host must be able to read messages to preview, index or post them.
use relay_protocol::chat_features::{
    ChatFeatureSettings, ChatFeatures, CreateWebhook, Webhook, WebhookSecret,
};

const CHAT_FEATURES_PATH: &str = "/api/settings/chat-features";
const WEBHOOKS_PATH: &str = "/api/webhooks";

#[derive(Default)]
struct ChatAdmin {
    draft: Option<ChatFeatureSettings>,
    hook_name: String,
    hook_channel: String,
    /// Name and full address of a webhook whose secret was just made. Shown once.
    secret: Option<(String, String)>,
    delete_confirm: Option<String>,
}

fn chat_features_visible(bootstrap: &Bootstrap) -> bool {
    bootstrap
        .capabilities
        .iter()
        .any(|c| c == relay_protocol::chat_features::WEBHOOKS_CAPABILITY)
        && (bootstrap.has_permission(PERMISSION_ADMIN)
            || bootstrap.has_permission(PERMISSION_CHANNELS))
}

impl RelayApp {
    /// Replies for this page. Returns true when the reply was handled here.
    fn chat_features_received(&mut self, key: &str, data: &Value) -> bool {
        match key {
            "action:chat-features" => {
                if let Ok(features) = serde_json::from_value::<ChatFeatures>(data.clone()) {
                    self.admin_data.insert("chat-features".into(), data.clone());
                    self.admin_ui.chat.draft = None;
                    if let Some(bootstrap) = self.bootstrap.as_mut().map(Arc::make_mut) {
                        bootstrap.chat_features = features;
                    }
                    self.notice = Some(("Chat features saved".into(), Instant::now()));
                } else {
                    self.error = Some(
                        "The server returned unexpected chat settings. Reload this page.".into(),
                    );
                }
                true
            }
            "action:webhook-secret" => {
                match serde_json::from_value::<WebhookSecret>(data.clone()) {
                    Ok(secret) => {
                        let address =
                            format!("{}{}", self.login.url.trim_end_matches('/'), secret.path);
                        self.admin_ui.chat.secret = Some((secret.webhook.name, address));
                        self.admin_ui.chat.hook_name.clear();
                    }
                    Err(_) => {
                        self.error = Some(
                            "The server returned an unexpected webhook. Reload this page.".into(),
                        );
                    }
                }
                self.refresh_admin_data("webhooks", WEBHOOKS_PATH);
                true
            }
            "action:webhooks" => {
                self.admin_ui.chat.delete_confirm = None;
                self.notice = Some(("Webhooks updated".into(), Instant::now()));
                self.refresh_admin_data("webhooks", WEBHOOKS_PATH);
                true
            }
            _ => false,
        }
    }

    pub(super) fn chat_features_settings_ui(&mut self, ui: &mut egui::Ui, bootstrap: &Bootstrap) {
        settings_heading(
            ui,
            "Chat features & webhooks",
            "Extras that run on the host of this community.",
        );
        if !bootstrap.chat_features.available {
            crate::settings_ui::description(
                ui,
                "These features need an open community. In a protected community the host cannot read messages, so it cannot preview links, search them or post for other services. Your choices are kept and start working if the community becomes open.",
            );
        }
        if bootstrap.has_permission(PERMISSION_ADMIN) {
            self.chat_feature_toggles_ui(ui);
            crate::settings_ui::divider(ui);
        }
        if bootstrap.has_permission(PERMISSION_CHANNELS) {
            self.webhooks_ui(ui, bootstrap);
        }
    }

    fn chat_feature_toggles_ui(&mut self, ui: &mut egui::Ui) {
        self.ensure_admin_data("chat-features", CHAT_FEATURES_PATH);
        let Some(features) = self
            .admin_data
            .get("chat-features")
            .and_then(|data| serde_json::from_value::<ChatFeatures>(data.clone()).ok())
        else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Loading chat features…");
            });
            return;
        };
        let saving = self
            .admin_requests
            .values()
            .any(|key| key == "action:chat-features");
        let draft = self.admin_ui.chat.draft.get_or_insert(features.settings);
        ui.add_enabled_ui(!saving, |ui| {
            crate::settings_ui::switch_row(
                ui,
                "chat-link-previews",
                "Link Previews",
                "The host fetches the title, description and picture of links posted here, so members' PCs never contact those sites. Members can still turn previews off for themselves.",
                &mut draft.link_previews,
            );
            crate::settings_ui::switch_row(
                ui,
                "chat-community-search",
                "Fast Community Search",
                "Search uses the message index the host already keeps. No extra program runs; a search costs about as much as loading a page of messages.",
                &mut draft.community_search,
            );
        });
        let draft = *draft;
        if draft != features.settings
            && ui
                .add_enabled(!saving, primary("Save chat features"))
                .clicked()
        {
            self.admin_request(
                AdminMethod::Put,
                CHAT_FEATURES_PATH.into(),
                serde_json::to_value(draft).unwrap_or(Value::Null),
                "action:chat-features".into(),
            );
        }
    }

    fn webhooks_ui(&mut self, ui: &mut egui::Ui, bootstrap: &Bootstrap) {
        crate::settings_ui::section_heading(
            ui,
            "Webhooks",
            "Let other services post into a text channel: GitHub, CI, monitoring or your own scripts.",
        );
        crate::settings_ui::description(
            ui,
            "Each webhook has a secret address. Anyone with it can post as the webhook, so keep it like a password. Add /github or /slack to the address for those formats.",
        );
        if let Some((name, address)) = self.admin_ui.chat.secret.clone() {
            egui::Frame::none()
                .fill(c_card())
                .rounding(8.0)
                .inner_margin(Margin::same(10.0))
                .show(ui, |ui| {
                    ui.label(RichText::new(format!("Address for {name}")).strong());
                    ui.label("Copy it now. Relay will not show it again.");
                    ui.add(egui::Label::new(RichText::new(&address).monospace()).wrap(true));
                    ui.horizontal(|ui| {
                        if ui.add(secondary("Copy address")).clicked() {
                            ui.output_mut(|output| output.copied_text = address.clone());
                        }
                        if ui.add(secondary("Done")).clicked() {
                            self.admin_ui.chat.secret = None;
                        }
                    });
                });
            ui.add_space(8.0);
        }
        self.ensure_admin_data("webhooks", WEBHOOKS_PATH);
        let text_channels: Vec<(String, String)> = bootstrap
            .channels
            .iter()
            .filter(|c| c.kind == "text")
            .map(|c| (c.id.clone(), c.name.clone()))
            .collect();
        let channel_name = |id: &str| {
            text_channels.iter().find(|(cid, _)| cid == id).map_or_else(
                || "a removed channel".to_string(),
                |(_, name)| format!("#{name}"),
            )
        };
        let busy = self
            .admin_requests
            .values()
            .any(|key| key == "action:webhooks" || key == "action:webhook-secret");
        let hooks: Option<Vec<Webhook>> = self
            .admin_data
            .get("webhooks")
            .and_then(|data| serde_json::from_value(data.clone()).ok());
        match &hooks {
            None => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Loading webhooks…");
                });
            }
            Some(hooks) if hooks.is_empty() => {
                ui.label(RichText::new("No webhooks yet.").color(c_muted()));
            }
            Some(hooks) => {
                for hook in hooks {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(&hook.name).strong());
                        ui.label(
                            RichText::new(format!("posts to {}", channel_name(&hook.channel_id)))
                                .color(c_muted()),
                        );
                        if let Some(used) = &hook.last_used_at {
                            ui.label(
                                RichText::new(format!("· last used {}", display_time(used)))
                                    .color(c_muted()),
                            );
                        }
                        ui.add_enabled_ui(!busy, |ui| {
                            if ui
                                .small_button("New address")
                                .on_hover_text(
                                    "Replace the secret address. The old one stops working.",
                                )
                                .clicked()
                            {
                                self.admin_request(
                                    AdminMethod::Post,
                                    format!("{WEBHOOKS_PATH}/{}/token", hook.id),
                                    Value::Null,
                                    "action:webhook-secret".into(),
                                );
                            }
                            if self.admin_ui.chat.delete_confirm.as_deref()
                                == Some(hook.id.as_str())
                            {
                                if ui.small_button("Confirm delete").clicked() {
                                    self.admin_request(
                                        AdminMethod::Delete,
                                        format!("{WEBHOOKS_PATH}/{}", hook.id),
                                        Value::Null,
                                        "action:webhooks".into(),
                                    );
                                }
                                if ui.small_button("Keep").clicked() {
                                    self.admin_ui.chat.delete_confirm = None;
                                }
                            } else if ui.small_button("Delete").clicked() {
                                self.admin_ui.chat.delete_confirm = Some(hook.id.clone());
                            }
                        });
                    });
                }
            }
        }
        ui.add_space(8.0);
        if text_channels.is_empty() {
            ui.label("Create a text channel first.");
            return;
        }
        if !bootstrap.chat_features.available {
            return;
        }
        let at_limit = hooks
            .as_ref()
            .is_some_and(|h| h.len() >= relay_protocol::chat_features::MAX_WEBHOOKS);
        let chat = &mut self.admin_ui.chat;
        if !text_channels.iter().any(|(id, _)| *id == chat.hook_channel) {
            chat.hook_channel = text_channels[0].0.clone();
        }
        let mut create = false;
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut chat.hook_name)
                    .hint_text("Webhook name, like GitHub")
                    .desired_width(180.0)
                    .char_limit(64),
            );
            egui::ComboBox::from_id_source("webhook-channel")
                .selected_text(channel_name(&chat.hook_channel))
                .show_ui(ui, |ui| {
                    for (id, name) in &text_channels {
                        ui.selectable_value(&mut chat.hook_channel, id.clone(), format!("#{name}"));
                    }
                });
            let valid = relay_protocol::chat_features::valid_webhook_name(&chat.hook_name);
            create = ui
                .add_enabled(valid && !busy && !at_limit, primary("Create webhook"))
                .clicked();
        });
        if at_limit {
            ui.label(
                RichText::new("This community has the most webhooks it can have.").color(c_muted()),
            );
        }
        if create {
            let body = CreateWebhook {
                channel_id: chat.hook_channel.clone(),
                name: chat.hook_name.trim().to_string(),
            };
            self.admin_request(
                AdminMethod::Post,
                WEBHOOKS_PATH.into(),
                serde_json::to_value(body).unwrap_or(Value::Null),
                "action:webhook-secret".into(),
            );
        }
    }
}
