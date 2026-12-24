// SPDX-License-Identifier: AGPL-3.0-or-later

//! What a component with `#[rest]` can be given besides its own props:
//! `<Button id="save" onMouseEnter={...}>`. A prop of the same name wins.

use crate::attrs::{Attrs, IntoAttr, IntoClass, IntoHandler};

macro_rules! attributes {
    ($($method:ident $name:literal),* $(,)?) => {$(
        fn $method(self, value: impl IntoAttr) -> Self { self.with_attr($name, value) }
    )*};
}
macro_rules! handlers {
    ($($method:ident $capture:ident $name:literal),* $(,)?) => {$(
        fn $method<M>(self, handler: impl IntoHandler<M>) -> Self { self.with_handler($name, handler) }
        fn $capture<M>(self, handler: impl IntoHandler<M>) -> Self { self.with_capture($name, handler) }
    )*};
}

/// Implemented by `#[component]` for the builder of a component that has a
/// `#[rest]` parameter; `jsx!` calls these where the component has no such prop.
pub trait TakesAttrs: Sized {
    fn attrs_mut(&mut self) -> &mut Attrs;

    fn with_attr(mut self, name: &'static str, value: impl IntoAttr) -> Self {
        let attrs = self.attrs_mut();
        *attrs = std::mem::take(attrs).set(name, value);
        self
    }
    fn with_handler<M>(mut self, name: &'static str, handler: impl IntoHandler<M>) -> Self {
        let attrs = self.attrs_mut();
        *attrs = std::mem::take(attrs).on(name, handler);
        self
    }
    fn with_capture<M>(mut self, name: &'static str, handler: impl IntoHandler<M>) -> Self {
        let attrs = self.attrs_mut();
        *attrs = std::mem::take(attrs).on_capture(name, handler);
        self
    }
    fn class_name(self, value: impl IntoClass) -> Self {
        self.with_attr("class", crate::cx![value])
    }
    fn class(self, value: impl IntoClass) -> Self {
        self.with_attr("class", crate::cx![value])
    }

    attributes! {
        id "id", style "style", role "role", title "title", dir "dir", lang "lang", hidden "hidden", inert "inert",
        tab_index "tabindex", draggable "draggable", content_editable "contenteditable", spell_check "spellcheck",
        html_for "for", name "name", value "value", default_value "default_value", placeholder "placeholder", auto_focus "autofocus",
        auto_complete "autocomplete", auto_correct "autocorrect", auto_capitalize "autocapitalize", disabled "disabled",
        read_only "readonly", required "required", input_mode "inputmode", max_length "maxlength", min_length "minlength",
        pattern "pattern", min "min", max "max", step "step", rows "rows", wrap "wrap", accept "accept", multiple "multiple",
        href "href", target "target", rel "rel", download "download", src "src", alt "alt", width "width", height "height",
        loading "loading", decoding "decoding", r#type "type", form "form",
    }
    handlers! {
        on_click on_click_capture "click", on_double_click on_double_click_capture "dblclick",
        on_aux_click on_aux_click_capture "auxclick", on_context_menu on_context_menu_capture "contextmenu",
        on_mouse_down on_mouse_down_capture "mousedown", on_mouse_up on_mouse_up_capture "mouseup",
        on_mouse_move on_mouse_move_capture "mousemove", on_mouse_over on_mouse_over_capture "mouseover",
        on_mouse_out on_mouse_out_capture "mouseout",
        on_pointer_down on_pointer_down_capture "pointerdown", on_pointer_up on_pointer_up_capture "pointerup",
        on_pointer_move on_pointer_move_capture "pointermove", on_pointer_cancel on_pointer_cancel_capture "pointercancel",
        on_key_down on_key_down_capture "keydown", on_key_up on_key_up_capture "keyup",
        on_reset on_reset_capture "reset",
        on_focus on_focus_capture "focusin", on_blur on_blur_capture "focusout",
        on_input on_input_capture "input", on_change on_change_capture "change", on_submit on_submit_capture "submit",
        on_before_input on_before_input_capture "beforeinput", on_paste on_paste_capture "paste",
        on_copy on_copy_capture "copy", on_cut on_cut_capture "cut", on_wheel on_wheel_capture "wheel",
        on_scroll on_scroll_capture "scroll", on_load on_load_capture "load", on_error on_error_capture "error",
        on_drag on_drag_capture "drag", on_drag_start on_drag_start_capture "dragstart", on_drag_end on_drag_end_capture "dragend",
        on_drag_enter on_drag_enter_capture "dragenter", on_drag_over on_drag_over_capture "dragover",
        on_drag_leave on_drag_leave_capture "dragleave", on_drop on_drop_capture "drop",
        on_touch_start on_touch_start_capture "touchstart", on_touch_move on_touch_move_capture "touchmove",
        on_touch_end on_touch_end_capture "touchend", on_touch_cancel on_touch_cancel_capture "touchcancel",
        on_animation_end on_animation_end_capture "animationend", on_transition_end on_transition_end_capture "transitionend",
        on_composition_start on_composition_start_capture "compositionstart",
        on_composition_end on_composition_end_capture "compositionend",
        // React has no `...Capture` that differs for these four.
        on_mouse_enter on_mouse_enter_capture "mouseenter", on_mouse_leave on_mouse_leave_capture "mouseleave",
        on_pointer_enter on_pointer_enter_capture "pointerenter", on_pointer_leave on_pointer_leave_capture "pointerleave",
    }
}
