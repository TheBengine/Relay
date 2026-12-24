// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/form/FormSwitch.tsx

use crate::utils::bubble_input::{state_name, ToggleButton};
use crate::FocusRing;
use css::FormSwitch as styles;
use view::prelude::*;

/// Text of nothing but spaces is no label.
fn is_shown(node: &Node) -> bool {
    match node {
        Node::Empty => false,
        Node::Text(text) => !text.trim().is_empty(),
        _ => true,
    }
}

/// `ref` is told the outermost `<div>`; other attributes go nowhere, as in the source.
#[component]
pub fn Switch(
    id: Option<Str>,
    label: Node,
    description: Node,
    value: bool,
    on_change: Callback<bool>,
    disabled: bool,
    aria_label: Option<Str>,
    aria_labelled_by: Option<Str>,
    aria_described_by: Option<Str>,
    class_name: Option<Str>,
    compact: bool,
    #[rest] rest: Attrs,
) -> Node {
    let base_id = use_id();
    let label_id = format!("{base_id}-switch-label");
    let description_id = format!("{base_id}-switch-description");
    let switch_id = id.unwrap_or_else(|| format!("{base_id}-switch").into());
    let has_label = is_shown(&label);
    let has_description = is_shown(&description);
    let labelled_by = if has_label { Some(label_id.clone().into()) } else { aria_labelled_by };
    let described_by = cx![(has_description, description_id.clone()), aria_described_by];
    let root = use_ref(|| None::<HtmlElement>);
    let outer = rest.get("ref").cloned().map_or(Attrs::new(), |refs| Attrs::new().set("ref", refs));
    jsx! {
        <div {..outer} className={cx![styles::container, (compact, styles::compact), class_name]} data-flx="ui.form.switch.container">
            {(has_label || has_description).then(|| jsx! {
                <label
                    htmlFor={switch_id.clone()}
                    className={cx![styles::labelContainer, (!disabled, styles::clickable)]}
                    data-flx="ui.form.switch.label-container"
                >
                    {has_label.then(|| jsx! {
                        <span id={label_id} className={cx![styles::label, (disabled, styles::disabled)]} dir="auto" data-flx="ui.form.switch.label">{label}</span>
                    })}
                    {has_description.then(|| jsx! {
                        <span id={description_id} className={styles::description} dir="auto" data-flx="ui.form.switch.description">{description}</span>
                    })}
                </label>
            })}
            <FocusRing focusTarget={root} ringTarget={root} offset={-2.0} data-flx="ui.form.switch.focus-ring">
                <ToggleButton
                    role={"switch"}
                    ref={root}
                    id={switch_id}
                    checked={value}
                    onCheckedChange={on_change}
                    disabled={disabled}
                    className={cx![styles::switchRoot, (disabled, styles::disabled)]}
                    aria-label={if labelled_by.is_none() { aria_label } else { None }}
                    aria-labelledby={labelled_by}
                    aria-describedby={Some(described_by).filter(|ids| !ids.is_empty())}
                    data-flx="ui.form.switch.switch-root"
                >
                    <span
                        data-state={state_name(value)}
                        data-disabled={disabled.then_some("")}
                        className={styles::switchThumb}
                        data-flx="ui.form.switch.switch-thumb"
                    >
                        {if value {
                            jsx! {
                                <svg
                                    xmlns="http://www.w3.org/2000/svg" width="12" height="12" fill="currentColor" viewBox="0 0 256 256"
                                    className={styles::iconChecked} aria-hidden="true" data-flx="ui.form.switch.icon-checked"
                                >
                                    <path
                                        d="M232.49,80.49l-128,128a12,12,0,0,1-17,0l-56-56a12,12,0,1,1,17-17L96,183,215.51,63.51a12,12,0,0,1,17,17Z"
                                        data-flx="ui.form.switch.path"
                                    />
                                </svg>
                            }
                        } else {
                            jsx! {
                                <svg
                                    xmlns="http://www.w3.org/2000/svg" width="10" height="10" fill="currentColor" viewBox="0 0 256 256"
                                    className={styles::iconUnchecked} aria-hidden="true" data-flx="ui.form.switch.icon-unchecked"
                                >
                                    <path
                                        d="M208.49,191.51a12,12,0,0,1-17,17L128,145,64.49,208.49a12,12,0,0,1-17-17L111,128,47.51,64.49a12,12,0,0,1,17-17L128,111l63.51-63.52a12,12,0,0,1,17,17L145,128Z"
                                        data-flx="ui.form.switch.path--2"
                                    />
                                </svg>
                            }
                        }}
                    </span>
                </ToggleButton>
            </FocusRing>
        </div>
    }
}
