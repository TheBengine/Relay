// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/typing/rolling/RollingTypingText.tsx and typing/utils/TypingTierText.ts

use base::tr;
use css::TypingUsers as styles;
use state::typing::typing_send_throttle::TYPING_ROLLING_MAX_NAMES;
use state::user::locale_utils::get_formatting_locale;
use state::user::nickname_utils;
use state::{guild_members, Channel, User};
use std::rc::Rc;
use ui::i18n::Trans;
use view::prelude::*;

pub fn get_typing_tier_text(typing_user_count: usize) -> Str {
    if typing_user_count <= 4 || !matches!(&*get_formatting_locale(), "en-US" | "en-GB") {
        return tr!("Several people are typing...");
    }
    Str::Static(match typing_user_count {
        ..10 => "A handful of keyboard warriors are assembling...",
        10..15 => "A symphony of clacking keys is underway...",
        15..20 => "It's a full-blown typing fiesta in here",
        _ => "Whoa, it's a typing apocalypse",
    })
}

fn get_typist_name(user: &User, channel: &Channel) -> Str {
    nickname_utils::get_nickname(user, channel.guild_id, None)
}

fn get_typing_names(typing_users: &[Rc<User>], channel: &Channel, display_names: Option<&[Str]>) -> Node {
    let name = |(index, user): (usize, &Rc<User>)| {
        let member = channel.guild_id.and_then(|guild| guild_members().get_member(guild, user.id));
        let color = member.and_then(|member| member.color_string());
        let shown = display_names.and_then(|names| names.get(index).cloned());
        jsx! {
            <span key={user.id} className={styles::username} style={style! { "color" => color }}
                data-flx="channel.typing-users.get-typing-text.username">
                {shown.unwrap_or_else(|| get_typist_name(user, channel))}
            </span>
        }
    };
    let mut names = typing_users.iter().take(TYPING_ROLLING_MAX_NAMES).enumerate().map(name);
    match (names.next(), names.next(), names.next()) {
        (Some(a), Some(b), Some(c)) => jsx! { <>{a}<Trans>", "</Trans>{b}<Trans>" and "</Trans>{c}<Trans>" are typing..."</Trans></> },
        (Some(a), Some(b), None) => jsx! { <>{a}<Trans>" and "</Trans>{b}<Trans>" are typing..."</Trans></> },
        (a, ..) => jsx! { <>{a}<Trans>" is typing..."</Trans></> },
    }
}

pub fn get_rolling_typing_text(
    typing_users: &[Rc<User>],
    channel: &Channel,
    overflowing: bool,
    display_names: Option<&[Str]>,
) -> Node {
    let count = typing_users.len();
    if count == 0 {
        return Node::Empty;
    }
    if overflowing {
        let text = tr!("{count, plural, one {# person is typing...} other {# people are typing...}}", count = count);
        return text.into_node();
    }
    if count > TYPING_ROLLING_MAX_NAMES {
        return get_typing_tier_text(count).into_node();
    }
    get_typing_names(typing_users, channel, display_names)
}

pub fn get_rolling_typing_announcement(typing_users: &[Rc<User>], channel: &Channel) -> Str {
    if typing_users.len() > TYPING_ROLLING_MAX_NAMES {
        return get_typing_tier_text(typing_users.len());
    }
    let names: Vec<Str> = typing_users.iter().map(|user| get_typist_name(user, channel)).collect();
    match names.as_slice() {
        [] => Str::EMPTY,
        [a] => tr!("{a} is typing...", a),
        [a, b] => tr!("{a} and {b} are typing...", a, b),
        [a, b, c, ..] => tr!("{a}, {b} and {c} are typing...", a, b, c),
    }
}
