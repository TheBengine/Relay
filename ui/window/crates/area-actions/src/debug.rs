// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/devtools/components/debug/{DebugModal,MessageDebugModal,RecordDebugModal}.tsx

//! Developer mode: what the window knows of something, as text.

use base::{tr, wire, Str};
use css::{DebugModal as styles, Markup as markup};
use markdown::render::render;
use markdown::MarkdownOptions;
use markdown_ast::{flags_for, parse, MarkdownContext, Node as Ast};
use serde_json::{json, Map, Value};
use state::slots::{self, RecordDebug};
use state::Message;
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::dialogs::{modal, ModalSize};
use ui::tabs::{TabItem, Tabs};
use view::prelude::*;

#[derive(Clone, PartialEq)]
struct DebugTab {
    id: &'static str,
    label: Str,
    data: Value,
    summary: Option<Node>,
}

#[component]
fn DebugModal(title: Str, tabs: Rc<Vec<DebugTab>>) -> Node {
    let active = use_state(|| Str::from(tabs.first().map_or("", |tab| tab.id)));
    let shown = active.get();
    let tab = tabs.iter().find(|tab| *tab.id == *shown).or(tabs.first()).cloned();
    let content = match tab.as_ref().map(|tab| &tab.data) {
        None | Some(Value::Null) => "No data available".to_owned(),
        Some(Value::String(text)) => text.clone(),
        Some(data) => serde_json::to_string_pretty(data).unwrap_or_else(|_| "Unable to serialize data".to_owned()),
    };
    let code = Ast::CodeBlock { language: Some("json".into()), content, span: None };
    let items = tabs.iter().map(|tab| TabItem { key: tab.id.into(), label: jsx! { <>{tab.label.clone()}</> } }).collect::<Vec<_>>();
    jsx! {
        <modal::Root size={ModalSize::Large} data-flx="devtools.debug.debug-modal.modal-root">
            <modal::Header title={title} data-flx="devtools.debug.debug-modal.modal-header" />
            <modal::Content noPadding className={styles::content} data-flx="devtools.debug.debug-modal.content">
                <div className={styles::container} data-flx="devtools.debug.debug-modal.container">
                    {(items.len() > 1).then(|| jsx! {
                        <div className={styles::tabsSection} data-flx="devtools.debug.debug-modal.tabs-section">
                            <Tabs tabs={items} activeTab={shown} onTabChange={move |tab: Str| active.set(tab)} className={styles::tabs} />
                        </div>
                    })}
                    <div className={styles::scrollArea} data-flx="devtools.debug.debug-modal.scroll-area">
                        {tab.and_then(|tab| tab.summary).map(|summary| jsx! {
                            <section className={styles::summary} data-flx="devtools.debug.debug-modal.summary">
                                <h3 className={styles::summaryTitle} data-flx="devtools.debug.debug-modal.summary-title">{tr!("Summary")}</h3>
                                <div className={styles::summaryBody} data-flx="devtools.debug.debug-modal.summary-body">{summary}</div>
                            </section>
                        })}
                        <div className={styles::codeSection} data-flx="devtools.debug.debug-modal.code-section">
                            <div className={cx![markup::markup, styles::codeSurface]} data-flx="devtools.debug.debug-modal.code-surface">
                                {render(&[code], &MarkdownOptions::default())}
                            </div>
                        </div>
                    </div>
                </div>
            </modal::Content>
        </modal::Root>
    }
}

fn summary_item(label: Str, value: String) -> Node {
    jsx! {
        <div className={styles::summaryItem} data-flx="devtools.debug.debug-modal.summary-item.summary-item">
            <span className={styles::summaryLabel} data-flx="devtools.debug.debug-modal.summary-item.summary-label">{label}</span>
            <span className={styles::summaryValue} data-flx="devtools.debug.debug-modal.summary-item.summary-value">{value}</span>
        </div>
    }
}

/// The text with its tree and how long that took; the time is added to `total`.
fn parsed(content: &str, total: &mut f64) -> Value {
    let now = || web::window().and_then(|window| window.performance()).map_or(0.0, |clock| clock.now());
    let start = now();
    let nodes = parse(content, flags_for(MarkdownContext::StandardWithJumbo));
    let time = now() - start;
    *total += time;
    json!({ "content": content, "ast": nodes, "parseTime": time })
}

fn filled(text: Option<&Str>) -> Option<&Str> {
    text.filter(|text| !text.is_empty())
}

fn embed_trees(index: usize, embed: &wire::Embed, total: &mut f64) -> Value {
    let mut shown = Map::new();
    shown.insert("embed_index".into(), index.into());
    shown.insert("embed_type".into(), embed.r#type.to_string().into());
    if let Some(title) = filled(embed.title.value()) {
        shown.insert("title".into(), parsed(title, total));
    }
    if let Some(description) = filled(embed.description.value()) {
        shown.insert("description".into(), parsed(description, total));
    }
    let mut fields = Vec::new();
    for (index, field) in embed.fields.value().into_iter().flatten().enumerate() {
        let mut one = Map::from_iter([("field_index".into(), index.into()), ("inline".into(), json!(field.inline))]);
        for (key, text) in [("name", &field.name), ("value", &field.value)] {
            if !text.is_empty() {
                one.insert(key.into(), parsed(text, total));
            }
        }
        fields.push(Value::Object(one));
    }
    if !fields.is_empty() {
        shown.insert("fields".into(), fields.into());
    }
    shown.into()
}

/// The trees of all its texts, and the milliseconds they took together.
fn message_trees(message: &Message) -> Option<(Value, f64)> {
    let mut results = Map::new();
    let mut total = 0.0;
    if !message.content.is_empty() {
        results.insert("message_content".into(), parsed(&message.content, &mut total));
    }
    let embeds: Vec<_> = message.embeds.iter().enumerate().map(|(index, embed)| embed_trees(index, embed, &mut total)).collect();
    if !embeds.is_empty() {
        results.insert("embeds".into(), embeds.into());
    }
    (!results.is_empty()).then(|| (results.into(), total))
}

fn open(title: Str, tabs: Vec<DebugTab>, key: Option<String>) {
    let tabs = Rc::new(tabs);
    let shown = move || jsx! { <DebugModal title={title.clone()} tabs={tabs.clone()} /> };
    match key {
        Some(key) => modal_commands::push_with_key(shown, key),
        None => modal_commands::push(shown),
    };
}

fn debug_record(RecordDebug { label, title, record }: RecordDebug) {
    open(title, vec![DebugTab { id: "record", label, data: record, summary: None }], None);
}

fn debug_message(message: Rc<Message>) {
    let record = serde_json::to_value(message.to_wire()).unwrap_or_default();
    let (trees, total) = message_trees(&message).unzip();
    let summary = total.map(|total| summary_item(tr!("Total parsing time:"), format!("{total:.2} ms")));
    let tabs = vec![
        DebugTab { id: "record", label: tr!("Message record"), data: record, summary: None },
        DebugTab { id: "ast", label: tr!("Message AST"), data: trees.unwrap_or_default(), summary },
    ];
    open(tr!("Message debug"), tabs, Some(format!("message-debug-{}", message.id)));
}

pub fn register() {
    slots::RECORD_DEBUG.fill(debug_record);
    slots::MESSAGE_DEBUG.fill(debug_message);
}
