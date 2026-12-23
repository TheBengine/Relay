// SPDX-License-Identifier: AGPL-3.0-or-later

//! Stands in for stores and controls other parts do not have yet. Each goes as soon as the real one is there.

use base::Id;
use markdown::text::plaintext::{render_ast_to_plaintext, PlaintextOptions};
use state::messaging::message_commands::{jump_to_message, JumpToMessageOptions};
use state::{Channel, User};
use std::rc::Rc;
use view::prelude::*;

/// state: features/member/state/MemberList.ts, kept nowhere yet
pub struct MemberListStore {
    is_members_open: Obs<bool>,
    default_hidden_open: ObsMap<Id, bool>,
}
impl Default for MemberListStore {
    fn default() -> Self {
        let width = dom::window().inner_width().ok().and_then(|width| width.as_f64()).unwrap_or(1024.0);
        Self { is_members_open: Obs::new(width >= 1024.0), default_hidden_open: ObsMap::default() }
    }
}
rx::store!(pub fn member_list() -> MemberListStore = MemberListStore::default(););
impl MemberListStore {
    pub fn is_members_open(&self) -> bool {
        self.is_members_open.get()
    }
    pub fn toggle_members(&self) {
        self.is_members_open.set(!untracked(|| self.is_members_open.get()));
    }
    pub fn is_members_visible(&self, channel: Option<Id>, default_hidden_for_channel: bool) -> bool {
        self.is_members_open() && (!default_hidden_for_channel || self.is_default_hidden_channel_members_open(channel))
    }
    pub fn is_default_hidden_channel_members_open(&self, channel: Option<Id>) -> bool {
        channel.is_some_and(|channel| self.default_hidden_open.get(&channel) == Some(true))
    }
    pub fn toggle_default_hidden_channel_members(&self, channel: Option<Id>) {
        let Some(id) = channel else { return };
        let open = untracked(|| self.is_default_hidden_channel_members_open(channel));
        self.default_hidden_open.insert(id, !open);
    }
}

/// P3: features/member/hooks/useMemberListVisible.ts
pub fn use_can_fit_member_list() -> bool {
    const QUERY: &str = "(min-width: 1024px)";
    let query = || dom::window().match_media(QUERY).ok().flatten();
    let can_fit = use_state(move || query().is_some_and(|query| query.matches()));
    use_effect((), move || {
        let query = query()?;
        can_fit.set(query.matches());
        let list = query.clone();
        Some(Listener::new(&query, "change", move |_: web::Event| can_fit.set(list.matches())))
    });
    can_fit.get()
}
pub fn use_member_list_visible(channel: Option<Id>, default_hidden_for_channel: bool) -> bool {
    use_can_fit_member_list() && member_list().is_members_visible(channel, default_hidden_for_channel)
}

/// ui: ToastCommands.createToast({type: 'success'})
pub fn success_toast(text: Str) {
    web::console::info_1(&JsValue::from_str(&text));
}

/// shared: features/channel/components/ChannelUserTag.tsx beside a bot in the header
pub fn user_tag(system: bool, class_name: &'static str, data_flx: &'static str) -> Node {
    use css::ChannelUserTag as styles;
    let label = if system { base::tr!("System") } else { base::tr!("Bot") };
    jsx! {
        <span className={cx![styles::tag, styles::tagSm, class_name]} data-flx={data_flx}>
            <span className={cx![styles::text, styles::textSm]} data-flx="channel.user-tag.text"><ui::Trans>{label}</ui::Trans></span>
        </span>
    }
}

/// features/messaging/commands/FavoritesCommands.tsx `confirmHideFavorites`: waits for `ConfirmModal`; until then nothing is hidden.
pub fn confirm_hide_favorites() {
    web::console::warn_1(&"nothing asks yet whether to hide favourites".into());
}

/// P6: `useThreadPanelState`; is a thread, or the form for a new one, open beside this channel?
pub fn is_thread_panel_open(parent: Option<&Channel>) -> bool {
    let Some(parent) = parent.filter(|parent| state::thread_guilds().is_active(parent.guild_id)) else { return false };
    let thread = state::navigation().thread_id().and_then(|id| state::channel_threads().get_thread(id));
    thread.is_some_and(|thread| thread.parent_id == Some(parent.id))
        || state::thread_panel().get_create_target(parent.id).is_some()
}

/// P6: features/threads/components/ThreadHeaderButtons.tsx
pub fn has_threads_button(channel: &Channel) -> bool {
    use base::constants::thread_constants::TEXT_THREAD_PARENT_CHANNEL_TYPES;
    if !state::thread_guilds().is_active(channel.guild_id) {
        return false;
    }
    let kind = match channel.parent_id.filter(|_| channel.is_thread()) {
        Some(parent) => state::channels().get_channel(parent).map(|parent| parent.kind),
        None => Some(channel.kind),
    };
    kind.is_some_and(|kind| TEXT_THREAD_PARENT_CHANNEL_TYPES.contains(&kind))
}

/// P6: features/threads/hooks/useThreadFetchOnMiss.ts; is it still being looked for?
pub fn use_thread_fetch_on_miss(guild: Option<Id>, channel: Option<Id>) -> bool {
    let key = guild.zip(channel).filter(|(guild, _)| state::thread_guilds().is_active(*guild));
    let settled = use_state(|| None::<(Id, Id)>);
    use_effect(key, move || {
        let (guild, channel) = key?;
        let cancelled = std::rc::Rc::new(std::cell::Cell::new(false));
        view::spawn(with!((cancelled) async move {
            state::threads::thread_commands::ensure_thread_loaded(guild, channel).await;
            if !cancelled.get() {
                settled.set(key);
            }
        }));
        Some(move || cancelled.set(true))
    });
    key.is_some() && settled.get() != key
}
// ---- moderation/state/LocalUserSpamOverride.ts ----

/// `LocalUserSpamOverride.isUserMarkedAsSpammer`, without this person's own marks.
pub fn is_user_marked_as_spammer(user: &User) -> bool {
    const SPAMMER: u64 = base::constants::user_constants::public_user_flags::SPAMMER as u64;
    user.flags as u64 & SPAMMER == SPAMMER
}
/// `LocalUserSpamOverride.version`
pub fn spam_override_version() -> u32 {
    0
}

// ---- messaging/utils/MessageNavigator.ts and MessageCopyTextUtils.ts; the list's worker brings both into `shared` ----

/// Shows a message of this channel; `back` is the message the way back leads to.
pub fn go_to_message(channel_id: Id, message_id: Id, back: (Id, Id)) {
    let (return_channel_id, return_to_message_id) = back;
    if rx::untracked(|| state::navigation().channel_id()) == Some(channel_id) {
        jump_to_message(JumpToMessageOptions {
            channel_id,
            message_id,
            return_to_message_id: Some(return_to_message_id),
            return_channel_id: Some(return_channel_id),
            ..Default::default()
        });
        return;
    }
    let guild = rx::untracked(|| state::channels().get_channel(channel_id)).and_then(|channel| channel.guild_id);
    state::navigation::navigation_commands::navigate_to_message(guild, channel_id, message_id, Default::default());
}

/// `buildMessageContentCopyText`
pub fn build_message_content_copy_text(
    nodes: &[markdown_ast::Node],
    channel_id: Id,
    mention_channels: Rc<[base::wire::ChannelMention]>,
) -> Str {
    let options = PlaintextOptions {
        channel_id: Some(channel_id),
        include_emoji_names: true,
        include_link_urls: true,
        mention_channels: Some(mention_channels),
        ..Default::default()
    };
    let text = render_ast_to_plaintext(nodes, &options).replace("\r\n", "\n").replace('\u{a0}', " ");
    let mut lines: Vec<&str> = text.split('\n').collect();
    let last = lines.len().saturating_sub(1);
    for line in &mut lines[..last] {
        *line = line.trim_end_matches([' ', '\t']);
    }
    let mut joined = lines.join("\n");
    while joined.contains("\n\n\n") {
        joined = joined.replace("\n\n\n", "\n\n");
    }
    joined.trim().to_owned().into()
}
