// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelUserTag.tsx

use base::tr;
use css::ChannelUserTag as styles;
use ui::Trans;
use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UserTagVariant {
    Bot,
    System,
    Community,
    Op,
}

/// "Bot" or "System" beside a name; `large` is `size="lg"`.
#[component]
pub fn UserTag(class_name: Option<Str>, system: bool, variant: Option<UserTagVariant>, large: bool, #[rest] rest: Attrs) -> Node {
    let variant = variant.unwrap_or(if system { UserTagVariant::System } else { UserTagVariant::Bot });
    let label = match variant {
        UserTagVariant::Op => tr!("OP"),
        UserTagVariant::System => tr!("System"),
        UserTagVariant::Community => tr!("Community"),
        UserTagVariant::Bot => tr!("Bot"),
    };
    jsx! {
        <span className={cx![styles::tag, if large { styles::tagLg } else { styles::tagSm }, class_name]} data-flx="channel.user-tag.tag" {..rest}>
            <span className={cx![styles::text, if large { styles::textLg } else { styles::textSm }]} data-flx="channel.user-tag.text">
                <Trans>{label}</Trans>
            </span>
        </span>
    }
}
