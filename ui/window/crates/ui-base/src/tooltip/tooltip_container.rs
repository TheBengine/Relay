// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/tooltip/Tooltip.tsx: TooltipContainer

use super::TooltipPosition;
use crate::theme::rem_from_px::rem_from_px;
use crate::utils::app_zoom_css_px;
use css::Tooltip as styles;
use view::prelude::*;
use view::LazyText;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TooltipKind {
    #[default]
    Normal,
    Error,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TooltipMaxWidth {
    #[default]
    Default,
    Xl,
    None,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TooltipSize {
    #[default]
    Default,
    Large,
}

/// Nothing, an empty list, or text of spaces only.
fn is_blank(content: &Node) -> bool {
    match content {
        Node::Empty => true,
        Node::Text(text) => text.trim().is_empty(),
        Node::Fragment(_) => content.to_vec().is_empty(),
        _ => false,
    }
}

#[component]
pub(super) fn TooltipContainer(
    text: LazyText,
    kind: TooltipKind,
    position: TooltipPosition,
    max_width: TooltipMaxWidth,
    size: TooltipSize,
    arrow_ref: Ref<Option<HtmlElement>>,
    arrow_x: f64,
    arrow_y: f64,
) -> Node {
    let content = text.make();
    if is_blank(&content) {
        return Node::Empty;
    }
    let side = match position {
        TooltipPosition::Top => styles::tooltipTop,
        TooltipPosition::Left => styles::tooltipLeft,
        TooltipPosition::Right => styles::tooltipRight,
        TooltipPosition::Bottom => styles::tooltipBottom,
    };
    let arrow = match position {
        TooltipPosition::Top | TooltipPosition::Bottom => {
            style! { "left" => app_zoom_css_px(arrow_x), "margin-left" => px(0) }
        }
        _ => style! { "top" => app_zoom_css_px(arrow_y), "margin-top" => px(0) },
    };
    let widest = match max_width {
        TooltipMaxWidth::Default => rem_from_px(190),
        TooltipMaxWidth::Xl => rem_from_px(350),
        TooltipMaxWidth::None => "none".into(),
    };
    let color = if kind == TooltipKind::Error { styles::tooltipRed } else { styles::tooltipPrimary };
    jsx! {
        <div className={cx![styles::tooltip, side, color]} style={style! { "max-width" => widest }}
            data-flx="ui.tooltip.tooltip.tooltip-container.tooltip">
            <div ref={arrow_ref} className={cx![styles::tooltipPointer, styles::tooltipPointerBg]} style={&arrow}
                data-flx="ui.tooltip.tooltip.tooltip-container.tooltip-pointer" />
            <div className={styles::tooltipPointer} style={&arrow} data-flx="ui.tooltip.tooltip.tooltip-container.tooltip-pointer--2" />
            <div className={if size == TooltipSize::Large { styles::tooltipContentLarge } else { styles::tooltipContent }}
                data-flx="ui.tooltip.tooltip.tooltip-container.tooltip-content">
                {content}
            </div>
        </div>
    }
}
