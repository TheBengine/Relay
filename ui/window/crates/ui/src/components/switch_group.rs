// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/SwitchGroup.tsx

use super::form::Switch;
use css::SwitchGroup as styles;
use view::prelude::*;

#[component]
pub fn SwitchGroupItem(label: Node, value: bool, on_change: Callback<bool>, shortcut: Node, disabled: bool) -> Node {
    let label_id = use_id();
    let click = with!((on_change) move || {
        if !disabled {
            on_change.call(!value)
        }
    });
    jsx! {
        <div className={styles::item} data-flx="ui.switch-group.switch-group-item.item">
            <div className={styles::itemContent} data-flx="ui.switch-group.switch-group-item.item-content">
                <button
                    type="button"
                    className={cx![styles::itemLabel, (!disabled, styles::itemLabelInteractive), (disabled, styles::disabled)]}
                    disabled={disabled}
                    onClick={click}
                    aria-pressed={value}
                    data-flx="ui.switch-group.switch-group-item.item-label.click"
                >
                    <span id={label_id.clone()} className={styles::labelText} data-flx="ui.switch-group.switch-group-item.label-text">{label}</span>
                    {(!shortcut.is_empty()).then(|| jsx! {
                        <span className={styles::shortcut} data-flx="ui.switch-group.switch-group-item.shortcut">{shortcut}</span>
                    })}
                </button>
                <Switch label="" value={value} onChange={on_change} disabled={disabled} ariaLabelledBy={label_id} />
            </div>
        </div>
    }
}

#[component]
pub fn SwitchGroup(children: Node) -> Node {
    jsx! { <div className={styles::container} data-flx="ui.switch-group.container">{children}</div> }
}

