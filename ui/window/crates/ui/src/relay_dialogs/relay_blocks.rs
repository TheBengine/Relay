// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/components/RelayBlocks.tsx

//! What the flows and panels that the client describes are drawn with: pieces of text, and fields.

use super::{ChoiceRow, FlowBlock, FlowField, FlowFieldKind, FlowNumber, FlowText, FlowValue, Note, SliderRow};
use crate::button::{Button, ButtonVariant};
use crate::commands::text_copy_commands;
use crate::components::form::{Input, Switch};
use crate::components::qr_code::QRCodeCanvas;
use crate::radio_group::{RadioGroup, RadioOption};
use crate::warning_alert::WarningAlert;
use css::RelaySettings as styles;
use view::prelude::*;

#[component]
pub fn Block(block: FlowBlock) -> Node {
    match block {
        FlowBlock::Text(text) => jsx!(<span>{text}</span>),
        FlowBlock::Note(text) => jsx!(<Note>{text}</Note>),
        FlowBlock::Success(text) => jsx!(<p className={styles::badgeGood}>{text}</p>),
        FlowBlock::Error(text) => jsx!(<p className={styles::fieldError} role="alert">{text}</p>),
        FlowBlock::Warning { title, text } => jsx!(<WarningAlert title={title}>{text}</WarningAlert>),
        FlowBlock::Status { text, busy } => {
            let text = if busy && !text.ends_with('…') { format!("{text}…").into() } else { text };
            jsx!(<Note>{text}</Note>)
        }
        FlowBlock::Code { text, copy } => {
            let copy = copy.filter(|copy| !copy.is_empty()).map(|copy| {
                let copy = move || {
                    let copy = copy.clone();
                    view::spawn(async move {
                        text_copy_commands::copy(&copy, false).await;
                    });
                };
                jsx! {
                    <div className={styles::row}>
                        <Button small variant={ButtonVariant::Secondary} onClick={copy}>"Copy"</Button>
                    </div>
                }
            });
            // Nobody reads an invitation of several hundred letters: one line of it shows what it is,
            // and whoever marks that line still copies the whole.
            let long = text.len() > 120 && !text.contains(char::is_whitespace);
            let line = long.then(|| style! { "white-space" => "nowrap", "overflow" => "hidden", "text-overflow" => "ellipsis" });
            jsx! {
                <div className={styles::card}>
                    <div className={styles::mono} style={line}>{text}</div>
                    {copy}
                </div>
            }
        }
        FlowBlock::Progress { value, text } => {
            let width = format!("{}%", (value * 100.0 + 0.5).floor());
            jsx! {
                <div className={styles::stack}>
                    <div className={styles::meter}>
                        <div className={styles::meterFill} style={style! { "width" => width }} />
                    </div>
                    <Note>{text}</Note>
                </div>
            }
        }
        FlowBlock::Link { text, url } => jsx!(<a href={url} target="_blank" rel="noreferrer">{text}</a>),
        FlowBlock::Qr { data, label } => jsx!(<div role="img" aria-label={label}><QRCodeCanvas data={data} size={180} /></div>),
    }
}

/// Text is kept here while it is typed and sent soon after, at the latest when the field loses the
/// focus. `on_enter` is Enter in a text field, after what was typed is sent.
#[component]
pub fn Field(field: FlowField, on_input: Callback<(Str, FlowValue)>, on_enter: Option<Callback>, auto_focus: bool) -> Node {
    let FlowField { id, label, kind } = field;
    let given = match &kind {
        FlowFieldKind::Text(FlowText { value, .. }) => Some(value.clone()),
        _ => None,
    };
    let text = use_state(|| given.clone().unwrap_or_else(|| match &kind {
        FlowFieldKind::Password(FlowText { value, .. }) => value.clone(),
        _ => Str::default(),
    }));
    let focused = use_ref(|| false);
    let pending = use_ref(|| None::<Str>);
    let timer = use_ref(|| None::<Timer>);
    use_effect((id.clone(), given.clone()), move || {
        if let Some(value) = given.filter(|_| !focused.get()) {
            text.set(value);
        }
    });
    let input = with!((id) move |value: FlowValue| on_input.call((id.clone(), value)));
    let send = input.clone();
    let flush = use_latest(move |()| {
        timer.set(None);
        if let Some(value) = pending.take() {
            send(FlowValue::Text(value));
        }
    });
    let (is_password, of) = match kind {
        FlowFieldKind::Choice { value, options, error } => {
            let options = options.into_iter().map(|option| {
                RadioOption::new(option.value, option.label).desc(option.description).disabled(option.disabled)
            });
            return jsx! {
                <div className={styles::stack}>
                    <span className={styles::listRowTitle}>{label}</span>
                    <RadioGroup options={options.collect::<Vec<_>>()} value={value} onChange={move |value: Str| input(FlowValue::Text(value))} />
                    {error.filter(|error| !error.is_empty()).map(|error| jsx!(<p className={styles::fieldError}>{error}</p>))}
                </div>
            };
        }
        FlowFieldKind::Number(FlowNumber { value, min, max, step, unit, default, disabled }) => {
            return jsx! {
                <SliderRow id={id} label={label} value={value} min={min} max={max} step={step} unit={unit}
                    factoryDefault={default.unwrap_or(value)} disabled={disabled} onChange={move |value: f64| input(FlowValue::Number(value))} />
            };
        }
        FlowFieldKind::Select { value, options } => {
            return jsx!(<ChoiceRow id={id} label={label} value={value} options={options} onChange={move |value: Str| input(FlowValue::Text(value))} />);
        }
        FlowFieldKind::Check { description, value } => {
            return jsx!(<Switch label={label} description={description.into_node()} value={value} onChange={move |value: bool| input(FlowValue::Bool(value))} />);
        }
        FlowFieldKind::Text(of) => (false, of),
        FlowFieldKind::Password(of) => (true, of),
    };
    jsx! {
        <Input
            type={if is_password { "password" } else { "text" }}
            label={label}
            placeholder={of.placeholder}
            maxLength={of.max.unwrap_or(1024)}
            value={text.get()}
            error={of.error}
            autoComplete="off"
            spellCheck={false}
            autoFocus={auto_focus}
            onKeyDown={with!((flush) move |e: KeyboardEvent| {
                let Some(on_enter) = on_enter.as_ref().filter(|_| e.key() == "Enter" && !e.is_composing()) else { return };
                e.prevent_default();
                flush.run();
                on_enter.run();
            })}
            onFocus={move || focused.set(true)}
            onBlur={with!((flush) move || {
                focused.set(false);
                flush.run();
            })}
            onChange={move |e: AnyEvent| {
                let value = Str::from(e.value());
                text.set(value.clone());
                pending.set(Some(value));
                timer.set(Some(Timer::after(60, with!((flush) move || flush.run()))));
            }}
        />
    }
}
