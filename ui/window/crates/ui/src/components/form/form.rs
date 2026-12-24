// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/form/Form.tsx

use view::prelude::*;
use view::web::{HtmlFormElement, HtmlInputElement};

/// A browser sends a form on Enter only when it has a single text field or its own submit button.
/// Here the buttons stand in the footer of the window, outside the form.
fn submit_on_enter(e: &KeyboardEvent) {
    if e.key() != "Enter" || e.default_prevented() || e.is_composing() {
        return;
    }
    let form: HtmlFormElement = e.current();
    let Some(field) = e.target_element().and_then(|target| target.dyn_into::<HtmlInputElement>().ok()) else { return };
    if field.form().as_ref() != Some(&form) {
        return;
    }
    if !matches!(field.type_().as_str(), "text" | "password" | "email" | "number" | "url" | "tel") {
        return;
    }
    if field.get_attribute("role").as_deref() == Some("combobox") || field.closest("[role=combobox]").ok().flatten().is_some() {
        return;
    }
    e.prevent_default();
    let _ = form.request_submit();
}

/// `on_submit` is `form.submit(|values| work(async move { ... }))` of [`use_form`](super::use_form).
#[component]
pub fn Form(on_submit: Callback, children: Node, #[rest] mut rest: Attrs) -> Node {
    let own_key_down = rest.take_handler("keydown");
    let label = rest.text("aria-label").filter(|text| !text.is_empty());
    let labelled_by = rest.text("aria-labelledby").filter(|text| !text.is_empty());
    let own_style = match rest.get("style") {
        Some(view::Attr::Style(style)) => style.clone(),
        _ => Style::new(),
    };
    jsx! {
        <form
            data-flx="ui.form.form.form.prevent-default"
            {..rest}
            aria-label={label}
            aria-labelledby={labelled_by}
            style={style! { "display" => "contents" }.merge(own_style)}
            onKeyDown={move |e: KeyboardEvent| {
                if let Some(own) = &own_key_down {
                    own.call(e.fired());
                }
                submit_on_enter(&e);
            }}
            onSubmit={move |e: AnyEvent| {
                e.prevent_default();
                on_submit.run();
            }}
        >
            {children}
        </form>
    }
}
