// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/components/RelayBlocks.tsx

//! What dialogs and panels are drawn with that Relay's core describes.

use super::relay_controls::{ChoiceRow, Note, SliderRow};
use crate::relay::state::flow_types::{FlowBlock, FlowField, TextField};
use css::RelaySettings as styles;
use serde_json::Value;
use ui::commands::text_copy_commands;
use ui::components::form::{Input, Switch};
use ui::radio_group::{RadioGroup, RadioOption};
use ui::warning_alert::WarningAlert;
use ui::{Button, ButtonVariant};
use view::prelude::*;
use view::IntoNode;

const SEND_AFTER_MS: i32 = 60;

#[component]
pub fn Block(block: FlowBlock) -> Node {
    match block {
        FlowBlock::Text { text } => jsx! { <span>{text}</span> },
        FlowBlock::Note { text } => jsx! { <Note>{text}</Note> },
        FlowBlock::Success { text } => jsx! { <p className={styles::badgeGood}>{text}</p> },
        FlowBlock::Error { text } => jsx! { <p className={styles::fieldError} role="alert">{text}</p> },
        FlowBlock::Warning { title, text } => jsx! { <WarningAlert title={title}>{text}</WarningAlert> },
        FlowBlock::Status { text, busy } => {
            let shown = if busy && !text.ends_with('…') { format!("{text}…").into() } else { text };
            jsx! { <Note>{shown}</Note> }
        }
        FlowBlock::Code { text, copy } => jsx! {
            <div className={styles::card}>
                <div className={styles::mono}>{text}</div>
                {copy.filter(|copy| !copy.is_empty()).map(|copy| jsx! {
                    <div className={styles::row}>
                        <Button small variant={ButtonVariant::Secondary} onClick={move || {
                            let copy = copy.clone();
                            view::spawn(async move { let _ = text_copy_commands::copy(&copy, false).await; });
                        }}>"Copy"</Button>
                    </div>
                })}
            </div>
        },
        FlowBlock::Progress { value, text } => jsx! {
            <div className={styles::stack}>
                <div className={styles::meter}>
                    <div className={styles::meterFill} style={style! { "width" => format!("{}%", (value * 100.0).round()) }} />
                </div>
                <Note>{text}</Note>
            </div>
        },
        FlowBlock::Link { text, url } => jsx! { <a href={url} target="_blank" rel="noreferrer">{text}</a> },
    }
}

/// One value the core asks for; what is entered goes to it at once (`on_input`: which field, what).
#[component]
pub fn Field(
    field: FlowField,
    on_input: Callback<(Str, Value)>,
    /// Enter in a text field, after what was typed is sent.
    on_enter: Option<Callback>,
    auto_focus: bool,
) -> Node {
    match field {
        FlowField::Choice { id, label, value, options, error } => {
            let options = options.into_iter().map(|option| {
                RadioOption::new(option.value, option.label).desc(option.description).disabled(option.disabled)
            });
            jsx! {
                <div className={styles::stack}>
                    <span className={styles::listRowTitle}>{label}</span>
                    <RadioGroup options={options.collect::<Vec<_>>()} value={Some(value)}
                        onChange={move |value: Str| on_input.call((id.clone(), value.as_str().into()))} />
                    {error.map(|error| jsx! { <p className={styles::fieldError}>{error}</p> })}
                </div>
            }
        }
        FlowField::Number { id, label, value, min, max, step, unit, default, disabled } => jsx! {
            <SliderRow id={id.clone()} label={label} value={value} min={min} max={max} step={step} unit={unit.unwrap_or_default()}
                factoryDefault={default.unwrap_or(value)} disabled={disabled}
                onChange={move |value: f64| on_input.call((id.clone(), value.into()))} />
        },
        FlowField::Select { id, label, value, options } => {
            let options = options.into_iter().map(|option| (option.value, option.label));
            jsx! {
                <ChoiceRow id={id.clone()} label={label} value={value} options={options.collect::<Vec<_>>()}
                    onChange={move |value: Str| on_input.call((id.clone(), value.as_str().into()))} />
            }
        }
        FlowField::Check { id, label, description, value } => jsx! {
            <Switch label={label} description={description.into_node()} value={value}
                onChange={move |value: bool| on_input.call((id.clone(), value.into()))} />
        },
        FlowField::Text(field) => jsx! { <TextInput field={field} onInput={on_input} onEnter={on_enter} autoFocus={auto_focus} /> },
        FlowField::Password(field) => {
            jsx! { <TextInput field={field} password onInput={on_input} onEnter={on_enter} autoFocus={auto_focus} /> }
        }
    }
}

/// Text is kept here while typing and sent soon after; passwords are sent once and not kept by the core's view.
#[component]
fn TextInput(
    field: TextField,
    password: bool,
    on_input: Callback<(Str, Value)>,
    on_enter: Option<Callback>,
    auto_focus: bool,
) -> Node {
    let text = use_state(|| field.value.clone());
    let focused = use_ref(|| false);
    let pending = use_ref(|| None::<Str>);
    let timer = use_ref(|| None::<Timer>);
    use_effect((field.id.clone(), password, field.value.clone()), with!((field) move || {
        if !password && !focused.get() {
            text.set(field.value);
        }
    }));
    let send = use_latest(with!((field) move |()| {
        timer.set(None);
        if let Some(value) = pending.replace(None) {
            on_input.call((field.id.clone(), value.as_str().into()));
        }
    }));
    jsx! {
        <Input
            type={if password { "password" } else { "text" }}
            label={field.label}
            placeholder={field.placeholder}
            maxLength={field.max.unwrap_or(1024)}
            value={text.get()}
            error={field.error}
            autoComplete="off"
            spellCheck={false}
            autoFocus={auto_focus}
            onKeyDown={with!((send) move |event: KeyboardEvent| {
                let Some(on_enter) = on_enter.as_ref().filter(|_| event.key() == "Enter" && !event.is_composing()) else { return };
                event.prevent_default();
                send.run();
                on_enter.run();
            })}
            onFocus={move || focused.set(true)}
            onBlur={with!((send) move || {
                focused.set(false);
                send.run();
            })}
            onChange={move |event: AnyEvent| {
                let value = Str::from(event.value());
                text.set(value.clone());
                pending.set(Some(value));
                timer.set(Some(Timer::after(SEND_AFTER_MS, with!((send) move || send.run()))));
            }}
        />
    }
}
