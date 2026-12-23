// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/MentionBadge.tsx

use css::MentionBadge as styles;
use state::user::locale_utils::get_formatting_locale;
use ui_base::accessibility::accessibility;
use ui_base::motion::{AnimePresence, Transition};
use ui_base::{anime_element, target};
use view::prelude::*;

anime_element! { MentionBadgeSurface "flx-ui-mention-badge-surface" }

fn format_mention_count(count: u32) -> String {
    let number = |count: u32, options: &str| base::time::local_number(count.into(), &get_formatting_locale(), options);
    match count {
        100..=999 => number(99, "{}") + "+",
        1000.. => {
            let short = number(count, r#"{"notation":"compact","maximumFractionDigits":0}"#);
            short.replace(char::is_whitespace, "")
        }
        _ => number(count, "{}"),
    }
}

/// How often one was mentioned; `size` is `"small"` or `"medium"`.
#[component]
pub fn MentionBadge(mention_count: u32, #[default("medium")] size: &'static str) -> Node {
    if mention_count == 0 {
        return Node::Empty;
    }
    let size = if size == "small" { styles::badgeSmall } else { styles::badgeMedium };
    jsx! {
        <div className={cx![styles::badge, size]} data-flx="ui.mention-badge.badge">{format_mention_count(mention_count)}</div>
    }
}

#[component]
pub fn MentionBadgeAnimated(mention_count: u32, #[default("medium")] size: &'static str) -> Node {
    let visible = target! { "opacity" => 1, "scale" => 1 };
    let (from, tween) = if accessibility().use_reduced_motion() {
        (visible.clone(), Transition::tween(0.0))
    } else {
        (target! { "opacity" => 0, "scale" => 0.85 }, Transition::spring(500.0, 22.0))
    };
    jsx! {
        <AnimePresence enterOnMount={false} data-flx="ui.mention-badge.mention-badge-animated.anime-presence">
            {(mention_count > 0).then(|| jsx! {
                <MentionBadgeSurface className={styles::animatedWrapper} from={from} to={visible} leave={false} tween={tween}
                    data-flx="ui.mention-badge.mention-badge-animated.animated-wrapper">
                    <MentionBadge mentionCount={mention_count} size={size} />
                </MentionBadgeSurface>
            })}
        </AnimePresence>
    }
}
