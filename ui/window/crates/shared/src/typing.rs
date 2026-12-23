// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelTyping.tsx, the three dots alone

use view::prelude::*;

#[component]
pub fn Typing(class_name: Option<Str>, #[default(40.0)] size: f64, #[default("var(--typing-indicator-color, var(--text-chat))")] color: Str) -> Node {
    use css::Typing as styles;
    let scale = size / 40.0;
    let rem = ui::theme::rem_from_px;
    jsx! {
        <svg x={3.75 * scale} y={7.5 * scale} width={rem(17.5 * scale)} height={rem(5.0 * scale)} viewBox="0 0 20 5"
            className={class_name} style={style! { "color" => color.clone() }} role="img"
            aria-label={base::tr!("Typing indicator")} data-flx="channel.typing.img">
            <circle cx="2.5" cy="2.5" r="2.5" className={styles::dot} fill={color.clone()} data-flx="channel.typing.dot" />
            <circle cx="8.75" cy="2.5" r="2.5" className={styles::dot} fill={color.clone()} data-flx="channel.typing.dot--2" />
            <circle cx={15} cy="2.5" r="2.5" className={styles::dot} fill={color} data-flx="channel.typing.dot--3" />
        </svg>
    }
}
