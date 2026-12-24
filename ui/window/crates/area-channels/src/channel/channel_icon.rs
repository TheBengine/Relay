// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelIcon.tsx

use crate::from_slots;
use base::constants::channel_constants::channel_types;
use base::{Id, Permissions};
use icons::{Icon as Sign, *};
use state::{channels, permission, slots, Channel};
use std::rc::Rc;
use view::prelude::*;

/// Said of a channel besides what it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ChannelIconState {
    pub no_connect: bool,
    pub e2ee: bool,
    pub live: bool,
}

/// The kind is needed when the channel itself is not known.
#[derive(Clone, Copy)]
pub struct ChannelIconSource<'a> {
    pub kind: u32,
    pub channel: Option<&'a Channel>,
}

fn is_role_locked(kind: u32, channel: &Channel) -> bool {
    use channel_types::*;
    let Some(overwrite) = channel.guild_id.and_then(|guild| channel.overwrite(guild)) else { return false };
    let denies_view = overwrite.deny.has(Permissions::VIEW_CHANNEL);
    match kind {
        GUILD_VOICE | GUILD_STAGE_VOICE => denies_view || overwrite.deny.has(Permissions::CONNECT),
        GUILD_TEXT | GUILD_ANNOUNCEMENT | GUILD_FORUM | GUILD_MEDIA | GUILD_LINK => denies_view,
        _ => false,
    }
}

/// The sign, and the weight it is always drawn with.
pub fn resolve_channel_icon(source: ChannelIconSource, state: ChannelIconState) -> (IconRef, Weight) {
    use channel_types::*;
    let ChannelIconSource { kind, channel } = source;
    let pick = |usual: IconRef, locked: IconRef, mature: IconRef| match channel {
        Some(channel) if channel.nsfw => mature,
        Some(channel) if is_role_locked(kind, channel) => locked,
        _ => usual,
    };
    let sign = match kind {
        GUILD_ANNOUNCEMENT => {
            pick(AnnouncementChannelIcon::ICON, LockedAnnouncementChannelIcon::ICON, MatureAnnouncementChannelIcon::ICON)
        }
        GUILD_VOICE if state.e2ee => EncryptedVoiceChannelIcon::ICON,
        GUILD_VOICE if state.no_connect => LockedVoiceChannelIcon::ICON,
        GUILD_VOICE => pick(VoiceChannelIcon::ICON, LockedVoiceChannelIcon::ICON, MatureVoiceChannelIcon::ICON),
        GUILD_STAGE_VOICE if state.no_connect => LockedStageChannelIcon::ICON,
        GUILD_STAGE_VOICE => pick(StageChannelIcon::ICON, LockedStageChannelIcon::ICON, MatureStageChannelIcon::ICON),
        GUILD_LINK => pick(LinkChannelIcon::ICON, LockedLinkChannelIcon::ICON, MatureLinkChannelIcon::ICON),
        GUILD_FORUM => pick(ForumChannelIcon::ICON, LockedForumChannelIcon::ICON, MatureForumChannelIcon::ICON),
        GUILD_MEDIA => pick(MediaChannelIcon::ICON, LockedMediaChannelIcon::ICON, MatureMediaChannelIcon::ICON),
        GUILD_CATEGORY => return (CaretDownIcon::ICON, Weight::Bold),
        DM_PERSONAL_NOTES => return (NotePencilIcon::ICON, Weight::Fill),
        DM | GROUP_DM => return (AtIcon::ICON, Weight::Fill),
        ANNOUNCEMENT_THREAD | PUBLIC_THREAD | PRIVATE_THREAD => {
            let parent = channel.and_then(|channel| channels().get_channel(channel.parent_id?));
            if let Some(parent) = parent.filter(|parent| matches!(parent.kind, GUILD_FORUM | GUILD_MEDIA)) {
                let source = ChannelIconSource { kind: parent.kind, channel: Some(&parent) };
                return resolve_channel_icon(source, ChannelIconState::default());
            }
            if kind == PRIVATE_THREAD { PrivateThreadChannelIcon::ICON } else { ThreadChannelIcon::ICON }
        }
        _ => pick_text(kind, pick),
    };
    (sign, Weight::Regular)
}

fn pick_text(kind: u32, pick: impl Fn(IconRef, IconRef, IconRef) -> IconRef) -> IconRef {
    if kind == channel_types::GUILD_TEXT {
        pick(TextChannelIcon::ICON, LockedTextChannelIcon::ICON, MatureTextChannelIcon::ICON)
    } else {
        TextChannelIcon::ICON
    }
}

fn derive_state(channel: Option<&Channel>) -> ChannelIconState {
    let Some(channel) = channel.filter(|channel| channel.is_voice_like()) else { return ChannelIconState::default() };
    let voice = from_slots::voice_connection();
    ChannelIconState {
        no_connect: !permission().can(Permissions::CONNECT, channel),
        e2ee: voice.connected && voice.channel == Some(channel.id) && from_slots::call_encrypted(channel.id),
        live: false,
    }
}

#[component]
pub fn ChannelIcon(
    channel: Option<Rc<Channel>>,
    /// `channel_types`, when there is no channel.
    #[default(channel_types::GUILD_TEXT)]
    kind: u32,
    size: Option<Str>,
    live: bool,
    class_name: Option<Str>,
    #[default("channel.channel-icon.icon")] data_flx: Str,
) -> Node {
    let kind = channel.as_ref().map_or(kind, |channel| channel.kind);
    let state = ChannelIconState { live, ..derive_state(channel.as_deref()) };
    let (icon, weight) = resolve_channel_icon(ChannelIconSource { kind, channel: channel.as_deref() }, state);
    // The source's sign of the notes keeps its own name.
    let data_flx = if kind == channel_types::DM_PERSONAL_NOTES { "channel.channel-icon.personal-notes-glyph".into() } else { data_flx };
    jsx! {
        <Sign icon={icon} weight={weight} className={class_name.filter(|name| !name.is_empty())} size={size}
            style={style! { "color" => live.then_some("var(--status-online)") }} aria-hidden="true" data-flx={data_flx} />
    }
}

/// For [`slots::CHANNEL_ICON`].
pub fn channel_icon(asked: slots::ChannelIcon) -> Node {
    let slots::ChannelIcon { channel, kind, class_name, data_flx, size } = asked;
    let class_name = Some(class_name).filter(|name| !name.is_empty());
    jsx! { <KnownChannelIcon id={channel} kind={kind} size={size} className={class_name} data_flx={data_flx} /> }
}

#[component]
fn KnownChannelIcon(id: Option<Id>, kind: u32, size: Option<Str>, class_name: Option<Str>, data_flx: Str) -> Node {
    let channel = id.and_then(|id| channels().get_channel(id));
    jsx! { <ChannelIcon channel={channel} kind={kind} size={size} className={class_name} data_flx={data_flx} /> }
}
