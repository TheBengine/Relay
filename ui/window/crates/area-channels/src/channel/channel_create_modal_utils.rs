// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/utils/ChannelCreateModalUtils.ts. Left out: link, media and stage channels, which Relay does not offer

use base::constants::channel_constants::{channel_types, GUILD_TEXT_BASED_CHANNEL_TYPES};
use base::constants::limit_constants::{VOICE_CHANNEL_BITRATE_DEFAULT, VOICE_CHANNEL_CONNECTION_LIMIT_DEFAULT};
use base::constants::thread_constants::THREAD_ONLY_CHANNEL_TYPES;
use base::wire::Overwrite;
use base::{tr, Id, Permissions, Str};
use host::http::Error;
use serde_json::json;
use state::channel::channel_commands;
use state::navigation::navigation::NavigationMode;
use state::navigation::navigation_commands::select_channel;
use state::{thread_guilds, Channel};
use ui::commands::modal_commands;
use ui::radio_group::RadioOption;

/// `EXAMPLE_CHANNEL_NAME`
pub const EXAMPLE_CHANNEL_NAME: &str = "new-channel";

#[derive(Clone, PartialEq)]
pub struct FormInputs {
    pub name: String,
    /// `channel_types` in digits, like the radio buttons hold it.
    pub r#type: Str,
}

pub fn is_voice_like(kind: u32) -> bool {
    matches!(kind, channel_types::GUILD_VOICE | channel_types::GUILD_STAGE_VOICE)
}

pub fn get_channel_type_options(forums: bool) -> Vec<RadioOption> {
    let option = |kind: u32, name: Str, desc: Str| RadioOption::new(kind.to_string(), name).desc(desc);
    let mut options = vec![
        option(channel_types::GUILD_TEXT, tr!("Text"), tr!("Send messages, images, GIFs and emoji")),
        option(channel_types::GUILD_VOICE, tr!("Voice"), tr!("Hang out with voice, video and screen share")),
        option(channel_types::GUILD_ANNOUNCEMENT, tr!("Announcement"), tr!("Post updates other communities can follow")),
    ];
    if forums {
        options.push(option(channel_types::GUILD_FORUM, tr!("Forum"), tr!("Posts organized by topic and tags")));
    }
    options
}

/// Who may see a private channel: 0 a role, 1 a member.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ChannelCreateOverwrite {
    pub id: Id,
    pub kind: u32,
}

pub fn build_private_channel_overwrites(guild: Id, kind: u32, members: &[ChannelCreateOverwrite]) -> Vec<Overwrite> {
    let access = if is_voice_like(kind) { Permissions::VIEW_CHANNEL | Permissions::CONNECT } else { Permissions::VIEW_CHANNEL };
    let everyone = Overwrite { id: guild, r#type: 0, allow: Permissions::NONE, deny: Permissions::VIEW_CHANNEL };
    let chosen = members.iter().map(|one| Overwrite { id: one.id, r#type: one.kind, allow: access, deny: Permissions::NONE });
    std::iter::once(everyone).chain(chosen).collect()
}

fn select_later(guild: Id, channel: Id) {
    view::set_timeout(50, move || select_channel(Some(guild), Some(channel), None, NavigationMode::Push));
}

fn may_make(guild: Id, kind: u32) -> bool {
    !THREAD_ONLY_CHANNEL_TYPES.contains(&kind) || rx::untracked(|| thread_guilds().is_active(Some(guild)))
}

pub async fn create_channel(guild: Id, data: FormInputs, parent: Option<Id>, overwrites: Option<Vec<Overwrite>>) -> Result<(), Error> {
    let kind = data.r#type.parse().unwrap_or(channel_types::GUILD_TEXT);
    if !may_make(guild, kind) {
        return Ok(());
    }
    let is_voice = kind == channel_types::GUILD_VOICE;
    let mut asked = json!({
        "name": data.name,
        "type": kind,
        "parent_id": parent,
        "bitrate": is_voice.then_some(VOICE_CHANNEL_BITRATE_DEFAULT),
        "user_limit": is_voice_like(kind).then_some(0),
        "voice_connection_limit": is_voice.then_some(VOICE_CHANNEL_CONNECTION_LIMIT_DEFAULT),
    });
    if let Some(overwrites) = overwrites {
        asked["permission_overwrites"] = json!(overwrites);
    }
    let channel = channel_commands::create(guild, &asked).await?;
    let made = channel.r#type.or(kind);
    if GUILD_TEXT_BASED_CHANNEL_TYPES.contains(&made) || THREAD_ONLY_CHANNEL_TYPES.contains(&made) {
        select_later(guild, channel.id);
    }
    modal_commands::pop();
    Ok(())
}

pub async fn duplicate_channel(guild: Id, source: &Channel, name: String, close_modal: bool) -> Result<(), Error> {
    if !may_make(guild, source.kind) {
        return Ok(());
    }
    let voice = is_voice_like(source.kind);
    let asked = json!({
        "name": name,
        "url": null,
        "type": source.kind,
        "parent_id": source.parent_id,
        "bitrate": source.bitrate.filter(|_| voice),
        "user_limit": source.user_limit.filter(|_| voice),
        "voice_connection_limit": source.voice_connection_limit.filter(|_| source.kind == channel_types::GUILD_VOICE),
        "permission_overwrites": *source.permission_overwrites,
    });
    let channel = channel_commands::create(guild, &asked).await?;
    if GUILD_TEXT_BASED_CHANNEL_TYPES.contains(&channel.r#type.or(source.kind)) {
        select_later(guild, channel.id);
    }
    if close_modal {
        modal_commands::pop();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_private_voice_channel_lets_the_chosen_connect() {
        let made = build_private_channel_overwrites(Id(1), channel_types::GUILD_VOICE, &[ChannelCreateOverwrite { id: Id(7), kind: 1 }]);
        assert_eq!((made[0].id, made[0].deny), (Id(1), Permissions::VIEW_CHANNEL));
        assert!(made[1].allow.has(Permissions::VIEW_CHANNEL) && made[1].allow.has(Permissions::CONNECT));
    }
}
