// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/components/TokenRow.tsx: the `DialogTrigger` in `ColorControl`

use super::interactions::{use_focus_ring, use_hover, use_press};
use super::popover::{Dialog, Popover};
use super::ColorPickerPopover;
use view::prelude::*;
use view::web::Element;

/// A square in a colour that opens the picker. `data_flx` is the start of the names of its parts.
#[component]
pub fn ColorSwatch(
    /// Any colour CSS knows.
    css_color: Str,
    /// The same as `#RRGGBB`, for the picker.
    hex: Str,
    on_change: Callback<Str>,
    on_reset: Callback,
    aria_label: Str,
    dialog_label: Str,
    class_name: Str,
    popover_class_name: Str,
    data_flx: Str,
) -> Node {
    let open = use_state(|| false);
    let is_open = open.get();
    let swatch = use_ref(|| None::<Element>);
    let (is_pressed, press) = use_press(false, move || open.toggle());
    let (focus_state, focus_attributes) = use_focus_ring();
    let hover = use_hover(false);
    let (swatch_id, dialog_id) = (use_id(), use_id());
    let reset = move || {
        on_reset.run();
        open.set(false);
    };
    jsx! {
        <>
            <button {..press.chain(focus_attributes).chain(hover).merge(focus_state)} ref={swatch} id={&swatch_id} type="button"
                tabIndex={0} className={class_name} style={style! { "background-color" => css_color }} aria-label={aria_label}
                aria-expanded={if is_open { "true" } else { "false" }} aria-controls={is_open.then_some(&dialog_id)} data-rac=""
                data-pressed={(is_pressed || is_open).then_some("true")} data-flx={format!("{data_flx}.swatch")} />
            <Popover isOpen={is_open} onClose={move || open.set(false)} trigger={swatch} labelledBy={&swatch_id}
                className={popover_class_name} data-flx={format!("{data_flx}.popover")}>
                <Dialog id={&dialog_id} aria-label={dialog_label} data-flx={format!("{data_flx}.dialog")}>
                    <ColorPickerPopover color={hex} onChange={on_change} onReset={reset} />
                </Dialog>
            </Popover>
        </>
    }
}
