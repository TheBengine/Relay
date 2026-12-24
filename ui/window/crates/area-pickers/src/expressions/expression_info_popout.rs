// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/components/ExpressionInfoPopout.tsx and ExpressionHoverTooltipContent.tsx

use super::expression_info_card::{About, ExpressionInfoCard};
use base::tr;
use css::ExpressionHoverTooltipContent as styles;
use ui::i18n::Trans;
use ui_base::floating::Placement;
use ui_base::focus_ring::{FocusRing, Offset};
use ui_base::popover::{Popout, PopoutAnimation, PopoutRender};
use view::prelude::*;

const EXPRESSION_TOOLTIP_DELAY_MS: i32 = 500;
const EXPRESSION_TOOLTIP_NUDGE_PX: f64 = 4.0;
const CLICKABLE_ANCESTOR_SELECTOR: &str = r#"a, button, [role="button"], [role="link"]"#;

#[component]
fn ExpressionHoverTooltipContent(display_name: Str, preview_url: Option<Str>) -> Node {
    jsx! {
        <div className={styles::container} data-flx="expressions.expression-hover-tooltip-content.container">
            {preview_url.map(|url| jsx! {
                <img src={url} alt="" draggable={false} className={styles::preview}
                    data-flx="expressions.expression-hover-tooltip-content.preview" />
            })}
            <div className={styles::text} data-flx="expressions.expression-hover-tooltip-content.text">
                <div className={styles::name} data-flx="expressions.expression-hover-tooltip-content.name">{display_name}</div>
                <div className={styles::hint} data-flx="expressions.expression-hover-tooltip-content.hint">
                    <Trans>{tr!("Click to learn more")}</Trans>
                </div>
            </div>
        </div>
    }
}

fn should_open_on_click(event: MouseEvent) -> bool {
    if event.alt_key() || event.ctrl_key() || event.meta_key() || event.shift_key() {
        return false;
    }
    let element: web::Element = event.current();
    let parent = element.parent_element();
    parent.and_then(|parent| parent.closest(CLICKABLE_ANCESTOR_SELECTOR).ok()?).is_none()
}

/// Around an emoji or sticker in a message: a tip under the mouse, and what it is when it is clicked.
#[component]
pub fn ExpressionInfoPopout(
    about: About,
    /// In the tip.
    label: Str,
    /// On the card.
    display_name: Str,
    preview_url: Option<Str>,
    children: Node,
) -> Node {
    let preview_url = preview_url.filter(|url| !url.is_empty());
    let tooltip = with!((preview_url) move || jsx! {
        <ExpressionHoverTooltipContent displayName={label.clone()} previewUrl={preview_url.clone()} />
    });
    let card = move |popout: PopoutRender| {
        jsx! {
            <ExpressionInfoCard about={about} displayName={display_name.clone()} previewUrl={preview_url.clone()}
                onClose={popout.on_close} />
        }
    };
    jsx! {
        <Popout position={Placement::RIGHT_START} animationType={PopoutAnimation::ProfileSlide} constrainHeight={false}
            freezePosition keepOpenOnTargetUnmount tooltip={tooltip} tooltipDelay={EXPRESSION_TOOLTIP_DELAY_MS}
            tooltipNudge={EXPRESSION_TOOLTIP_NUDGE_PX} render={card} shouldOpenOnClick={should_open_on_click}
            data-flx="expressions.expression-info-popout.popout">
            <FocusRing offset={Offset::all(-2.0)} data-flx="expressions.expression-info-popout.focus-ring">{children}</FocusRing>
        </Popout>
    }
}
