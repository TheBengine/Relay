// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/state/Notification.ts

use super::message_notification_level::should_notify_at_level;
use super::message_notification_preview::build_message_notification_body;
use super::notification_utils::{self, show_notification, ShownNotification};
use crate::app::screen_reader_announcements::screen_reader_announcements;
use crate::forum::forum_notification_utils::{
    format_new_post_notification_suffix, resolve_new_post_notification_level,
};
use crate::live::{on_news, News};
use crate::messaging::messaging_message::{MentionSuppression, Message, MessageOptions};
use crate::navigation::routes;
use crate::read_state::quiet_stage_message::is_quiet_stage_message;
use crate::relationship::friends_tab::FriendsTab;
use crate::threads::thread_notification_utils::{is_thread_muted, resolve_thread_notification_level};
use crate::user::nickname_utils::{get_display_name, get_nickname};
use crate::*;
use base::constants::channel_constants::{channel_types, message_flags, message_types};
use base::constants::notification_constants::message_notifications;
use base::constants::status_constants::status_types;
use base::constants::user_constants::relationship_types;
use base::{tr, wire, Id, Str};
use rx::Obs;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::rc::Rc;
use ui::utils::lru::Lru;

const CACHE_SIZE: usize = 500;

/// `TTSNotificationMode`
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "u8", from = "u8")]
pub enum TtsNotificationMode {
    ForAllChannels = 0,
    ForCurrentChannel = 1,
    #[default]
    Never = 2,
}
impl From<TtsNotificationMode> for u8 {
    fn from(mode: TtsNotificationMode) -> u8 {
        mode as u8
    }
}
impl From<u8> for TtsNotificationMode {
    fn from(number: u8) -> Self {
        match number {
            0 => Self::ForAllChannels,
            1 => Self::ForCurrentChannel,
            _ => Self::Never,
        }
    }
}

struct NotificationData {
    message: Message,
    channel: Rc<Channel>,
}

pub struct NotificationStore {
    browser_notifications_enabled: Obs<bool>,
    unread_message_badge_enabled: Obs<bool>,
    tts_notification_mode: Obs<TtsNotificationMode>,
    /// Messages and friendships that somebody was told of.
    notified: RefCell<Lru<()>>,
}

rx::store!(pub fn notification() -> NotificationStore = NotificationStore {
    browser_notifications_enabled: Obs::default(),
    unread_message_badge_enabled: Obs::new(true),
    tts_notification_mode: Obs::default(),
    notified: RefCell::new(Lru::new(CACHE_SIZE, u64::MAX)),
};);

fn is_document_focused() -> bool {
    cfg!(target_arch = "wasm32") && {
        let document = view::dom::document();
        !document.hidden() && document.has_focus().unwrap_or(false)
    }
}

fn is_focused_for_notifications() -> bool {
    is_document_focused() || (slots::WINDOW_IS_FOCUSED.is_filled() && slots::WINDOW_IS_FOCUSED.call(()))
}

fn has_modal_open() -> bool {
    cfg!(target_arch = "wasm32") && ui::commands::modal_commands::has_modal_open()
}

/// Mentioned, or written to in private.
fn is_message_mention_like(channel: &Channel, message: &Message, ignore_everyone: bool) -> bool {
    let settings = user_guild_settings();
    let suppression = MentionSuppression {
        everyone: ignore_everyone || channel.is_dm() || settings.is_everyone_mention_suppressed(channel.guild_id),
        roles: settings.is_role_mention_suppressed(channel.guild_id),
    };
    message.is_mentioned_unless(suppression)
        || (channel.is_private() && !settings.is_guild_or_channel_muted(None, channel.id))
}

fn should_notify_based_on_settings(channel: &Channel, message: &Message) -> bool {
    if channel.is_thread() {
        let is_member = thread_memberships().is_member(channel.id);
        let level = if is_member {
            resolve_thread_notification_level(channel)
        } else {
            resolve_new_post_notification_level(channel, message.id).unwrap_or(message_notifications::ONLY_MENTIONS)
        };
        return should_notify_at_level(
            level,
            is_thread_muted(channel),
            is_message_mention_like(channel, message, !is_member),
        );
    }
    should_notify_at_level(
        user_guild_settings().resolve_effective_message_notifications(channel),
        user_guild_settings().is_guild_or_channel_muted(channel.guild_id, channel.id),
        is_message_mention_like(channel, message, false),
    )
}

fn play_message_sound(channel: &Channel) {
    if channel.is_private() {
        notification_utils::play_direct_message_notification_sound_if_enabled();
    } else {
        notification_utils::play_notification_sound_if_enabled();
    }
}

/// "Bo (#general, Our server)"
fn notification_title(message: &Message, channel: &Channel) -> Str {
    let author = get_nickname(&message.author, channel.guild_id, Some(channel.id));
    let name = channel.name.clone().unwrap_or_default();
    let guild = || channel.guild_id.and_then(|guild| guilds().get_guild(guild)).map(|guild| guild.name.clone());
    let context: Str = match channel.kind {
        channel_types::GUILD_TEXT
        | channel_types::GUILD_ANNOUNCEMENT
        | channel_types::GUILD_VOICE
        | channel_types::GUILD_STAGE_VOICE => {
            let is_voice = super::auto_ack_visibility::is_guild_voice_like_channel_type(channel.kind);
            let label = format!("{}{name}", if is_voice { "" } else { "#" });
            guild().map_or(label.clone(), |guild| format!("{label}, {guild}")).into()
        }
        channel_types::ANNOUNCEMENT_THREAD | channel_types::PUBLIC_THREAD | channel_types::PRIVATE_THREAD => {
            format_new_post_notification_suffix(channel, message.id).unwrap_or_else(|| {
                let parent = channel.parent_id.and_then(|parent| channels().get_channel(parent));
                let parent = parent.map(|parent| format!("#{}", parent.name.as_deref().unwrap_or_default()));
                let parts = [Some(format!("#{name}")), parent, guild().map(|guild| guild.to_string())];
                parts.into_iter().flatten().collect::<Vec<_>>().join(", ").into()
            })
        }
        channel_types::GROUP_DM if name.is_empty() => tr!("Group DM"),
        channel_types::GROUP_DM => name,
        _ => return author,
    };
    format!("{author} ({context})").into()
}

fn announce_mention(message: &Message, channel: &Channel) {
    let author = get_nickname(&message.author, channel.guild_id, Some(channel.id));
    let text = build_message_notification_body(message, true);
    screen_reader_announcements().announce(if channel.is_private() {
        tr!("Direct message from {authorName}: {messageText}", authorName = author, messageText = text)
    } else {
        tr!(
            "{authorName} mentioned you in {channelName}: {messageText}",
            authorName = author,
            channelName = channel.name.clone().unwrap_or_default(),
            messageText = text
        )
    });
}

impl NotificationStore {
    pub fn browser_notifications_enabled(&self) -> bool {
        self.browser_notifications_enabled.get()
    }
    pub fn unread_message_badge_enabled(&self) -> bool {
        self.unread_message_badge_enabled.get()
    }
    /// `toggleUnreadMessageBadge`
    pub fn set_unread_message_badge_enabled(&self, enabled: bool) {
        self.unread_message_badge_enabled.set(enabled);
    }
    pub fn tts_notification_mode(&self) -> TtsNotificationMode {
        self.tts_notification_mode.get()
    }
    pub fn set_tts_notification_mode(&self, mode: TtsNotificationMode) {
        self.tts_notification_mode.set(mode);
    }
    pub fn handle_notification_permission_granted(&self) {
        self.browser_notifications_enabled.set(true);
    }
    pub fn handle_notification_permission_denied(&self) {
        self.browser_notifications_enabled.set(false);
    }

    pub fn is_viewing_channel(&self, channel_id: Id) -> bool {
        let visible = navigation().channel_id().or_else(|| selected_channel().current_channel_id());
        visible == Some(channel_id) || navigation().thread_id() == Some(channel_id)
    }

    fn was_notified(&self, key: &str) -> bool {
        self.notified.borrow_mut().get(key).is_some()
    }
    fn mark_notified(&self, key: &str) {
        drop(self.notified.borrow_mut().insert(Str::from(key.to_owned()), (), 0));
    }

    fn validate_notification_data(&self, message: &wire::Message) -> Option<NotificationData> {
        let author = message.author.value()?.id;
        let kind = message.r#type.or(message_types::DEFAULT);
        let channel = channels().get_channel(message.channel_id)?;
        let nothing = (channel.is_private() && runtime_config().direct_messages_disabled())
            || (Some(author) == users().current_user_id() && kind != message_types::POLL_RESULT)
            || relationships().is_blocked(author)
            || &*local_presence().get_status() == status_types::DND
            || message.flags.or(0) & message_flags::SUPPRESS_NOTIFICATIONS != 0
            || self.was_notified(&message.id.to_string())
            || guild_mature_content_agree().should_show_gate(Some(channel.id), channel.guild_id);
        users().get_current_user().filter(|_| !nothing)?;
        let options = MessageOptions { preserve_missing_reactions: true, ..Default::default() };
        Some(NotificationData { message: Message::with_options(message, options), channel })
    }

    fn show_background_notification(&self, NotificationData { message, channel }: &NotificationData) {
        play_message_sound(channel);
        if !self.browser_notifications_enabled.get() {
            return;
        }
        let url = match channel.guild_id.filter(|guild| *guild != Id::FAVORITES) {
            Some(guild) => routes::channel_message(guild, channel.id, message.id),
            None => routes::dm_channel_message(channel.id, message.id),
        };
        show_notification(ShownNotification {
            title: notification_title(message, channel),
            body: build_message_notification_body(message, false),
            url: Some(url),
            play_sound: false,
        });
    }

    /// Whether somebody was told of it, by a sound at least.
    pub fn handle_message_create(&self, message: &wire::Message) -> bool {
        let kind = message.r#type.or(message_types::DEFAULT);
        if streamer_mode().should_disable_notifications()
            || is_quiet_stage_message(kind, message.mention_everyone.or(false))
        {
            return false;
        }
        let author = message.author.value().map(|author| author.id);
        let is_focused_viewing_channel = author != users().current_user_id()
            && !author.is_some_and(|author| relationships().is_blocked(author))
            && channels().get_channel(message.channel_id).is_some()
            && self.is_viewing_channel(message.channel_id)
            && is_focused_for_notifications();
        let has_modal_open = is_focused_viewing_channel && has_modal_open();
        let key = message.id.to_string();
        if is_focused_viewing_channel && !has_modal_open {
            notification_utils::play_same_channel_notification_sound_if_enabled();
            self.mark_notified(&key);
            return true;
        }
        let Some(data) = self.validate_notification_data(message) else { return false };
        if !should_notify_based_on_settings(&data.channel, &data.message) {
            return false;
        }
        self.mark_notified(&key);
        if is_message_mention_like(&data.channel, &data.message, false) {
            announce_mention(&data.message, &data.channel);
        }
        if has_modal_open {
            play_message_sound(&data.channel);
        } else {
            self.show_background_notification(&data);
        }
        true
    }

    pub fn handle_relationship_notification(&self, relationship: &wire::Relationship, updated: bool) {
        if updated
            || runtime_config().friends_disabled()
            || streamer_mode().should_disable_notifications()
            || !self.browser_notifications_enabled.get()
            || &*local_presence().get_status() == status_types::DND
        {
            return;
        }
        let user = relationship.user.value().map_or(relationship.id, |user| user.id);
        let Some(user) = users().get_user(user) else { return };
        let kind = relationship.r#type.cloned().unwrap_or_default();
        let key = format!("relationship_{kind}_{}", user.id);
        if self.was_notified(&key) {
            return;
        }
        let name = get_display_name(&user);
        let (title, body) = match kind {
            relationship_types::INCOMING_REQUEST => {
                friends_tab().set_tab(FriendsTab::Pending);
                (tr!("Friend request"), tr!("{displayName} sent you a friend request", displayName = name))
            }
            relationship_types::FRIEND => {
                (tr!("Friend added"), tr!("{displayName} is now your friend!", displayName = name))
            }
            _ => return,
        };
        show_notification(ShownNotification { title, body, url: Some(routes::ME.into()), play_sound: true });
        self.mark_notified(&key);
    }
}

pub fn start() {
    let store = notification();
    host::storage::persist("Notification")
        .field("browserNotificationsEnabled", &store.browser_notifications_enabled)
        .field("unreadMessageBadgeEnabled", &store.unread_message_badge_enabled)
        .field("ttsNotificationMode", &store.tts_notification_mode)
        .start();
    notification_utils::start();
    on_news(|news| {
        rx::untracked(|| match news {
            News::MessageCreated(message) => drop(notification().handle_message_create(message)),
            News::Relationship { relationship, updated } => {
                notification().handle_relationship_notification(relationship, *updated);
            }
            _ => {}
        })
    });
}
