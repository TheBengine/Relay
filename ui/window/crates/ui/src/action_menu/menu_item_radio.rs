// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/MenuItemRadio.tsx

use super::context_menu::{use_context_menu_close, SelectableMenuItem};
use css::ContextMenu as styles;
use css::MenuItemRadio as radio;
use view::prelude::*;

#[component]
pub fn MenuItemRadio(
    label: Option<Str>,
    children: Node,
    icon: Node,
    selected: bool,
    disabled: bool,
    on_select: Option<Callback>,
    close_on_select: bool,
    #[rest] rest: Attrs,
) -> Node {
    let close = use_context_menu_close();
    let act = move || {
        if disabled {
            return;
        }
        if let Some(select) = &on_select {
            select.run();
        }
        if close_on_select {
            close.run();
        }
    };
    let text = label.clone().unwrap_or_else(|| children.text().into());
    let visible = label.map_or(children, |label| jsx! { <>{label}</> });
    let button = if selected { radio::radioButtonSelected } else { radio::radioButtonUnselected };
    jsx! {
        <SelectableMenuItem selected={selected} onAction={act} isDisabled={disabled} shouldCloseOnSelect={close_on_select}
            className={cx![styles::item, styles::checkboxItem, (disabled, styles::disabled)]} textValue={text} {..rest}>
            <div className={styles::itemLabel} data-flx="ui.action-menu.menu-item-radio.item-label">
                <div className={radio::labelContent} data-flx="ui.action-menu.menu-item-radio.div">
                    {(!icon.is_empty()).then(|| jsx! {
                        <span className={radio::icon} data-flx="ui.action-menu.menu-item-radio.span">{icon}</span>
                    })}
                    <span className={radio::labelText} data-flx="ui.action-menu.menu-item-radio.span--2">{visible}</span>
                </div>
            </div>
            <div className={styles::checkboxIndicator} aria-hidden="true" data-flx="ui.action-menu.menu-item-radio.checkbox-indicator">
                <div className={cx![radio::radioButton, button]} data-flx="ui.action-menu.menu-item-radio.div">
                    {selected.then(|| jsx! {
                        <div className={radio::radioIndicator} data-flx="ui.action-menu.menu-item-radio.div--2" />
                    })}
                </div>
            </div>
        </SelectableMenuItem>
    }
}
