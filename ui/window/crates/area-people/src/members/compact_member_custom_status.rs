// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/CompactMemberCustomStatus.tsx

use super::awaiting::with_tooltip;
use state::expressions::custom_emoji_image_url::build_custom_emoji_url;
use state::expressions::emoji_utils::get_emoji_url;
use base::Id;
use css::CustomStatusDisplay as shared_styles;
use ui_base::hooks::{use_text_overflow, TextOverflow};
use state::presence;
use state::user::custom_status::{get_custom_status_text, normalize_custom_status, CustomStatus};
use view::prelude::*;

fn sanitize_text(text: &str) -> String {
    let mut lines = text.split(['\r', '\n']).filter(|line| !line.is_empty()).collect::<Vec<_>>().join(" ");
    if text.starts_with(['\r', '\n']) {
        lines.insert(0, ' ');
    }
    lines.trim().to_owned()
}

fn render_emoji(status: &CustomStatus) -> Option<Node> {
    if let Some(id) = status.emoji_id {
        return Some(jsx! {
            <img src={build_custom_emoji_url(id, false, None)} alt={status.emoji_name.clone()} draggable={false}
                className={shared_styles::statusEmoji} data-flx="channel.compact-member-custom-status.emoji" />
        });
    }
    let name = status.emoji_name.as_ref()?;
    let url = get_emoji_url(name)?;
    Some(jsx! {
        <img src={url} alt={name} draggable={false} className={shared_styles::statusEmoji}
            data-flx="channel.compact-member-custom-status.unicode-emoji" />
    })
}

/// `custom_status`: `None` asks for the person's own, `Some(None)` says that they have none.
#[component]
pub fn CompactMemberCustomStatus(
    class_name: Option<Str>,
    custom_status: Option<Option<CustomStatus>>,
    user_id: Option<Id>,
    #[default(true)] show_text: bool,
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
    let full_text = normalized.as_ref().and_then(|status| get_custom_status_text(Some(status)));
    let is_overflowing = use_text_overflow(container_ref, full_text.as_deref(), TextOverflow { measure_text_range: true, ..Default::default() });
    let Some(normalized) = normalized else { return Node::Empty };
    let text = normalized.text.as_deref().map(sanitize_text).filter(|text| show_text && !text.is_empty());
    let emoji = render_emoji(&normalized);
    if emoji.is_none() && text.is_none() {
        return Node::Empty;
    }
    let content = jsx! {
        <div ref={container_ref}
            className={cx![shared_styles::content, shared_styles::singleLine, shared_styles::constrained, class_name]}
            data-flx="channel.compact-member-custom-status.content">
            {emoji}
            {text.map(|text| jsx! {
                <span className={shared_styles::truncatedText} data-flx="channel.compact-member-custom-status.text">{text}</span>
            })}
        </div>
    };
    with_tooltip(full_text.filter(|text| is_overflowing && !text.is_empty()), content)
}

#[cfg(test)]
mod tests {
    use super::sanitize_text;

    #[test]
    fn puts_a_status_on_one_line() {
        assert_eq!(sanitize_text(" a\r\n\nb \nc\n"), "a b  c");
    }
}
