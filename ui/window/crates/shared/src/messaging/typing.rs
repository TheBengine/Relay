// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelTyping.tsx

use base::tr;
use css::Typing as styles;
use ui_base::theme::rem_from_px;
use view::prelude::*;

/// Three dots that breathe while somebody types.
#[component]
pub fn Typing(
    class_name: Option<Str>,
    #[default(40.0)] size: f64,
    style: Option<Style>,
    #[default("var(--typing-indicator-color, var(--text-chat))")] color: Str,
) -> Node {
    let scale = size / 40.0;
    let style = style.unwrap_or_default().merge(style! { "color" => color.clone() });
    jsx! {
        <svg x={3.75 * scale} y={7.5 * scale} width={rem_from_px(17.5 * scale)} height={rem_from_px(5.0 * scale)}
            viewBox="0 0 20 5" className={class_name} style={style} role="img" aria-label={tr!("Typing indicator")}
            data-flx="channel.typing.img">
            <circle cx="2.5" cy="2.5" r="2.5" className={styles::dot} fill={color.clone()} data-flx="channel.typing.dot" />
            <circle cx="8.75" cy="2.5" r="2.5" className={styles::dot} fill={color.clone()} data-flx="channel.typing.dot--2" />
            <circle cx="15" cy="2.5" r="2.5" className={styles::dot} fill={color} data-flx="channel.typing.dot--3" />
        </svg>
    }
}
