// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/shared/custom_status_display/CustomStatusDisplay.tsx. Pressing the emoji
// (`onEmojiPress`) and a place to write one (`showPlaceholder`) are for phones only.

use base::unicode_emojis::unicode_emojis;
use base::Id;
use css::CustomStatusDisplay as styles;
use icons::PencilIcon;
use shared::use_should_animate::{use_should_animate, ShouldAnimateKind};
use state::expressions::emoji_utils::get_emoji_url;
use state::messaging::media_proxy_utils::set_path_query_params;
use state::user::avatar_utils;
use state::user::custom_status::{get_custom_status_text, normalize_custom_status, CustomStatus};
use state::{emoji, presence};
use ui::{Tooltip, Trans};
use ui_base::focus_ring::FocusRing;
use ui_base::hooks::{use_text_overflow, TextOverflow};
use ui_base::theme::rem_from_px;
use view::prelude::*;

const EXPRESSION_TOOLTIP_DELAY_MS: i32 = 500;
const FLX: &str = "app.custom-status-display.custom-status-display";

fn sanitize_text(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    let mut in_break = false;
    for letter in text.chars() {
        let is_break = matches!(letter, '\r' | '\n');
        if !is_break {
            shown.push(letter);
        } else if !in_break {
            shown.push(' ');
        }
        in_break = is_break;
    }
    shown.trim().to_owned()
}

pub fn custom_emoji_url(id: Id, animated: bool) -> Str {
    set_path_query_params(&avatar_utils::get_emoji_url(id, animated, None), &[("size", Some("128".into()))])
}

fn is_emoji_animatable(status: &CustomStatus) -> bool {
    let Some(id) = status.emoji_id else { return false };
    emoji().get_emoji_by_id(id).map(|emoji| emoji.animated).or(status.emoji_animated).unwrap_or(false)
}

fn emoji_display_name(status: &CustomStatus) -> Str {
    let name = status.emoji_name.clone().unwrap_or_default();
    if status.emoji_id.is_some() {
        return format!(":{name}:").into();
    }
    unicode_emojis().display_name(&name).map_or(name, Str::from)
}

#[derive(Clone, Copy)]
struct Movement {
    on_parent_hover: bool,
    always: bool,
    allowed: bool,
}

/// The picture, and what stands for it where pictures are not seen.
fn render_status_emoji(status: &CustomStatus, movement: Movement) -> Option<(Node, Str)> {
    let name = status.emoji_name.clone();
    let picture = |url: &Str, more: &'static str, number: &str| jsx! {
        <img src={url} alt={name.clone()} draggable={false} className={cx![styles::statusEmoji, (!more.is_empty(), more)]}
            data-flx={format!("{FLX}.render-status-emoji.status-emoji{number}")} />
    };
    let Some(id) = status.emoji_id else {
        let name = status.emoji_name.clone()?;
        return Some((picture(&get_emoji_url(&name)?, "", "--5"), name));
    };
    let still = custom_emoji_url(id, false);
    let moving = is_emoji_animatable(status).then(|| custom_emoji_url(id, true));
    let node = match moving {
        Some(moving) if movement.always => picture(if movement.allowed { &moving } else { &still }, "", ""),
        Some(moving) if movement.on_parent_hover => jsx! {
            <span className={styles::statusEmojiWrapper} data-flx={format!("{FLX}.render-status-emoji.status-emoji-wrapper")}>
                {picture(&still, styles::staticEmoji, "--2")}
                {movement.allowed.then(|| picture(&moving, styles::animatedEmoji, "--3"))}
            </span>
        },
        _ => picture(&still, "", "--4"),
    };
    Some((node, format!(":{}:", name.unwrap_or_default()).into()))
}

/// `custom_status`: `None` asks for the person's own, `Some(None)` says that they have none. With `on_edit` it is a button.
/// `max_lines` 0 is as many as it takes.
#[component]
pub fn CustomStatusDisplay(
    class_name: Option<Str>,
    custom_status: Option<Option<CustomStatus>>,
    user_id: Option<Id>,
    #[default(true)] show_tooltip: bool,
    allow_jumbo_emoji: bool,
    #[default(1)] max_lines: u32,
    on_edit: Option<Callback>,
    constrained: bool,
    animate_on_parent_hover: bool,
    always_animate: bool,
) -> Node {
    let container_ref = use_ref(|| None::<HtmlElement>);
    let status = custom_status.unwrap_or_else(|| presence().get_custom_status(user_id?));
    let expiry_tick = use_state(|| 0u32);
    expiry_tick.get();
    let normalized = normalize_custom_status(status.as_ref());
    use_effect(status, with!((normalized) move || {
        let delay = (normalized?.expires_at? - base::time::now()).clamp(0.0, f64::from(i32::MAX));
        Some(Timer::after(delay as i32, move || expiry_tick.update(|tick| *tick += 1)))
    }));
    let text = normalized.as_ref().and_then(|status| status.text.as_deref()).map(sanitize_text).filter(|text| !text.is_empty());
    let overflow = TextOverflow { check_vertical: max_lines > 1, measure_text_range: true };
    let is_overflowing = use_text_overflow(container_ref, text.as_deref(), overflow);
    let is_animatable = normalized.as_ref().is_some_and(is_emoji_animatable);
    let allowed = use_should_animate(
        ShouldAnimateKind::CustomStatusEmoji,
        is_animatable,
        animate_on_parent_hover || always_animate,
        false,
    );
    let Some(status) = normalized else { return Node::Empty };
    let has_emoji = status.emoji_id.is_some() || status.emoji_name.is_some();
    if !has_emoji && status.text.is_none() {
        return Node::Empty;
    }
    let is_emoji_only = status.text.is_none();
    let is_editable = on_edit.is_some();
    let clamps = max_lines > 1 && !is_emoji_only;

    let movement = Movement { on_parent_hover: animate_on_parent_hover, always: always_animate, allowed };
    let emoji = render_status_emoji(&status, movement).map(|(picture, alt)| {
        let within = if is_editable { "render-editable-emoji" } else { "render-emoji-node" };
        let hidden = |number: &str| jsx! {
            <span className={styles::hiddenVisually} data-flx={format!("{FLX}.{within}.hidden-visually{number}")}>{&alt}</span>
        };
        match (show_tooltip, is_editable) {
            (true, _) => jsx! {
                <Tooltip text={emoji_display_name(&status)} delay={EXPRESSION_TOOLTIP_DELAY_MS}>
                    <span className={styles::emojiTooltipTrigger} data-flx={format!("{FLX}.status-emoji-with-tooltip.trigger-component")}>
                        {picture}
                        {hidden(if is_editable { "" } else { "--3" })}
                    </span>
                </Tooltip>
            },
            (false, true) => jsx! { <>{picture}{hidden("--2")}</> },
            (false, false) => jsx! {
                <span className={styles::emojiTooltipTrigger} data-flx={format!("{FLX}.render-emoji-node.emoji-tooltip-trigger")}>
                    {picture}
                    {hidden("--4")}
                </span>
            },
        }
    });
    let number = if is_editable { "" } else { "--2" };
    let content = jsx! {
        <div ref={container_ref}
            className={cx![
                styles::content, class_name, (allow_jumbo_emoji && is_emoji_only, styles::jumbo),
                (max_lines == 1 && !is_emoji_only, styles::singleLine), (clamps, styles::clamped),
                (constrained && !is_editable, styles::constrained),
            ]}
            style={clamps.then(|| style! { "--max-lines" => max_lines })} data-flx={format!("{FLX}.content{number}")}>
            {(!is_editable).then(|| jsx! {
                <span className={styles::hiddenVisually} data-flx={format!("{FLX}.hidden-visually")}><Trans>"Custom status: "</Trans></span>
            })}
            {emoji}
            {text.map(|text| jsx! {
                <span className={styles::truncatedText} data-flx={format!("{FLX}.truncated-text{number}")}>{text}</span>
            })}
        </div>
    };
    let content = match on_edit {
        None => content,
        Some(on_edit) => jsx! {
            <FocusRing offset={-2}>
                <button type="button" onClick={on_edit}
                    className={cx![
                        styles::editableWrapper, (!is_emoji_only, styles::editableTextHover), (is_emoji_only, styles::editableEmojiOnly),
                    ]}
                    data-flx={format!("{FLX}.editable-wrapper.button")}>
                    {content}
                    {is_emoji_only.then(|| jsx! {
                        <PencilIcon size={rem_from_px(12)} weight="bold" className={styles::editPencilIcon} data-flx={format!("{FLX}.edit-pencil-icon")} />
                    })}
                </button>
            </FocusRing>
        },
    };
    match get_custom_status_text(Some(&status)).filter(|_| show_tooltip && is_overflowing) {
        Some(full_text) => jsx! { <Tooltip text={full_text}>{content}</Tooltip> },
        None => content,
    }
}

#[cfg(test)]
mod tests {
    use super::sanitize_text;

    #[test]
    fn puts_a_status_on_one_line() {
        assert_eq!(sanitize_text(" a\r\n\nb \nc\n"), "a b  c");
    }
}
