// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/MentionBadge.tsx

use state::user::locale_utils::get_formatting_locale;
use css::MentionBadge as styles;
use ui_base::accessibility::accessibility;
use ui_base::motion::{AnimePresence, Transition};
use view::prelude::*;

ui_base::anime_element! { MentionBadgeSurface "flx-ui-mention-badge-surface" }

pub fn format_mention_count(count: u32) -> String {
    match count {
        100..=999 => "99+".into(),
        1000.. => {
            let options = r#"{"notation":"compact","maximumFractionDigits":0}"#;
            base::time::local_number(count.into(), &get_formatting_locale(), options).replace(char::is_whitespace, "")
        }
        _ => base::numbers::number(count.into()),
    }
}

/// `size`: `small` or `medium`. Without mentions there is nothing.
#[component]
pub fn MentionBadge(mention_count: u32, #[default("medium")] size: &'static str) -> Node {
    if mention_count == 0 {
        return Node::Empty;
    }
    jsx! {
        <div className={cx![styles::badge, if size == "small" { styles::badgeSmall } else { styles::badgeMedium }]}
            data-flx="ui.mention-badge.badge">
            {format_mention_count(mention_count)}
        </div>
    }
}

/// Springs up when the first mention comes.
#[component]
pub fn MentionBadgeAnimated(mention_count: u32, #[default("medium")] size: &'static str) -> Node {
    let visible = ui_base::target! { "opacity" => 1, "scale" => 1 };
    let (from, tween) = if accessibility().use_reduced_motion() {
        (visible.clone(), Transition::tween(0.0))
    } else {
        (ui_base::target! { "opacity" => 0, "scale" => 0.85 }, Transition::spring(500.0, 22.0))
    };
    jsx! {
        <AnimePresence enterOnMount={false}>
            {(mention_count > 0).then(|| jsx! {
                <MentionBadgeSurface key="badge" className={styles::animatedWrapper} from={from} to={visible} leave={false} tween={tween}
                    data-flx="ui.mention-badge.mention-badge-animated.animated-wrapper">
                    <MentionBadge mentionCount={mention_count} size={size} />
                </MentionBadgeSurface>
            })}
        </AnimePresence>
    }
}
