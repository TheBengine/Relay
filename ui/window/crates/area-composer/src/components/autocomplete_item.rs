// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/AutocompleteItem.tsx

use super::autocomplete_types::AutocompleteList;
use css::AutocompleteItem as styles;
use view::prelude::*;

/// One suggestion, the one at `index` of `list`.
#[component]
pub fn AutocompleteItem(
    list: AutocompleteList,
    index: usize,
    icon: Option<Node>,
    name: Node,
    description: Option<Str>,
    /// Besides what the list does when the mouse comes.
    on_mouse_enter: Option<Callback>,
    #[rest] rest: Attrs,
) -> Node {
    let is_selected = index == list.keyboard_focus_index;
    let (on_select, enter, leave) = (list.on_select.clone(), list.on_mouse_enter.clone(), list.on_mouse_leave.clone());
    let entered = move || {
        if let Some(more) = &on_mouse_enter {
            more.run();
        }
        enter.call(index);
    };
    let icon = icon.map(|icon| jsx! { <div className={styles::icon} data-flx="channel.autocomplete-item.icon">{icon}</div> });
    let description = description.filter(|description| !description.is_empty()).map(|description| jsx! {
        <div className={styles::description} data-flx="channel.autocomplete-item.description">
            <span data-flx="channel.autocomplete-item.span">{description}</span>
        </div>
    });
    jsx! {
        <button type="button" className={styles::button} onClick={move || on_select.call(index)} onPointerEnter={entered}
            onPointerLeave={move || leave.run()} ref={list.row(index)} role="option"
            aria-selected={if is_selected { "true" } else { "false" }} tabIndex={-1} id={list.option_id(index)}
            data-flx="channel.autocomplete-item.button.select" {..rest}>
            <div className={cx![styles::container, list.is_active(index).then_some(styles::selected)]}
                data-flx="channel.autocomplete-item.container">
                <div className={styles::content} data-flx="channel.autocomplete-item.content">
                    {icon}
                    <div className={styles::nameWrapper} data-flx="channel.autocomplete-item.name-wrapper">
                        <div className={styles::name} data-flx="channel.autocomplete-item.name">{name}</div>
                    </div>
                    {description}
                </div>
            </div>
        </button>
    }
}
