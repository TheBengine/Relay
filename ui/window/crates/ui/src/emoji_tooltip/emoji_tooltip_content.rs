// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/emoji_tooltip_content/EmojiTooltipContent.tsx

use crate::components::spinner::Spinner;
use crate::FocusRing;
use css::EmojiTooltipContent as styles;
use view::prelude::*;

/// `ref={}` is told of the outermost element.
#[component]
pub fn EmojiTooltipContent(
    emoji: Node,
    emoji_url: Option<Str>,
    emoji_alt: Option<Str>,
    emoji_key: Option<Str>,
    primary_content: Node,
    subtext: Node,
    is_loading: bool,
    class_name: Option<Str>,
    emoji_class_name: Option<Str>,
    on_click: Option<Callback>,
    interactive: bool,
    #[rest] rest: Attrs,
) -> Node {
    let shown_emoji = match emoji_url.filter(|url| emoji.is_empty() && !url.is_empty()) {
        Some(url) => jsx! {
            <img
                key={emoji_key.unwrap_or_default()}
                src={url}
                alt={emoji_alt}
                draggable={false}
                className={cx![styles::emoji, emoji_class_name]}
                data-flx="ui.emoji-tooltip-content.emoji-tooltip-content.render-emoji.emoji"
            />
        },
        None => emoji,
    };
    let content = jsx! { <>
        {shown_emoji}
        {if is_loading {
            jsx! {
                <div className={cx![styles::textContainer, styles::loading]} data-flx="ui.emoji-tooltip-content.emoji-tooltip-content.text-container">
                    <Spinner />
                </div>
            }
        } else {
            jsx! {
                <div className={styles::textContainer} data-flx="ui.emoji-tooltip-content.emoji-tooltip-content.text-container--2">
                    {primary_content}
                    {(!subtext.is_empty()).then(|| jsx! {
                        <div className={styles::subtext} data-flx="ui.emoji-tooltip-content.emoji-tooltip-content.subtext">{subtext}</div>
                    })}
                </div>
            }
        }}
    </> };
    let class = cx![styles::container, class_name];
    match on_click.filter(|_| interactive) {
        Some(on_click) => jsx! {
            <div {..rest} className={class} data-flx="ui.emoji-tooltip-content.emoji-tooltip-content.container">
                <FocusRing offset={-2.0} data-flx="ui.emoji-tooltip-content.emoji-tooltip-content.focus-ring">
                    <button type="button" className={styles::inner} onClick={on_click}
                        data-flx="ui.emoji-tooltip-content.emoji-tooltip-content.inner.click.button">
                        {content}
                    </button>
                </FocusRing>
            </div>
        },
        None => jsx! {
            <div {..rest} className={class} data-flx="ui.emoji-tooltip-content.emoji-tooltip-content.container--2">
                <div className={styles::inner} data-flx="ui.emoji-tooltip-content.emoji-tooltip-content.inner">{content}</div>
            </div>
        },
    }
}
