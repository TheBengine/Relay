// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/settings/RelayPanel.tsx

//! A page of the settings that Relay's core describes, see `state/flow_types.rs`.

use crate::relay::components::relay_blocks::{Block, Field};
use crate::relay::components::relay_controls::FieldError;
use crate::relay::modals::{Typed, TypedConfirmModal};
use crate::relay::screens::open_flow;
use crate::relay::state::flow_types::{FlowAction, PanelRow, PanelSection, PanelView, Tone};
use base::Id;
use css::RelaySettings as styles;
use host::relay::{self, RelayError};
use serde::Deserialize;
use serde_json::{json, Value};
use state::slots;
use state::user::settings_utils::settings_constants::get_user_settings_tab;
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::dialogs::shared::{SettingsSection, SettingsTabContainer, SettingsTabContent};
use ui::state::unsaved_changes::{unsaved_changes, TabData};
use ui::warning_alert::WarningAlert;
use ui::Button;
use view::prelude::*;
use view::IntoNode;

/// What a page knows while it is open.
#[derive(Clone, Copy, PartialEq)]
struct Panel {
    name: &'static str,
    guild: Option<Id>,
    view: State<Option<Rc<PanelView>>>,
    error: State<Option<RelayError>>,
    pending: State<Option<Str>>,
}

impl Panel {
    fn reload(self) {
        // Settings that name no community are about the one on screen.
        let on_screen = rx::untracked(|| state::selected_guild().selected_guild_id());
        view::spawn(async move {
            let params = json!({"panel": self.name, "guild_id": self.guild, "on_screen": on_screen});
            match relay::invoke::<PanelView>("panel.get", &params).await {
                Ok(view) => self.view.set(Some(Rc::new(view))),
                Err(refused) => self.error.set(Some(refused)),
            }
        });
    }

    async fn act(self, action: Str, row: Option<Str>, typed: Option<Str>) {
        self.pending.set(Some(action.clone()));
        self.error.set(None);
        let params = json!({"panel": self.name, "guild_id": self.guild, "action": action, "row": row, "typed": typed});
        if let Err(refused) = relay::invoke::<Value>("panel.action", &params).await {
            self.error.set(Some(refused));
        }
        self.pending.set(None);
    }

    fn press(self, action: &FlowAction, row: Option<Str>) {
        if let Some(opens) = &action.opens_flow {
            let mut params = opens.params.clone().unwrap_or_default();
            params.insert("guild_id".into(), json!(self.guild));
            return open_flow(&opens.kind, params, None);
        }
        if let Some(tab) = &action.opens_tab {
            return slots::OPEN_USER_SETTINGS.call(get_user_settings_tab(tab).map(|tab| tab.kind));
        }
        let id = action.id.clone();
        let Some(confirm) = action.confirm.clone() else { return view::spawn(self.act(id, row, None)) };
        let run = Typed::new(move |typed| {
            let work = self.act(id.clone(), row.clone(), Some(typed));
            async move {
                work.await;
                Ok(())
            }
        });
        modal_commands::push(modal_commands::modal(move || {
            let confirm = confirm.clone();
            let prompt = confirm.typed.as_ref().map(|typed| Str::from(format!("Type {typed} to confirm.")));
            jsx! {
                <TypedConfirmModal title={confirm.title} body={confirm.body} expected={confirm.typed} prompt={prompt}
                    confirmLabel={confirm.label} run={run.clone()} />
            }
        }));
    }

    fn button(self, action: &FlowAction, row: Option<Str>) -> Node {
        let pending = self.pending.get();
        let action = action.clone();
        let press = with!((action) move || self.press(&action, row.clone()));
        jsx! {
            <Button key={action.id.clone()} small variant={ui::ButtonVariant::from(action.variant)} disabled={!action.enabled || pending.is_some()}
                submitting={pending.as_ref() == Some(&action.id) || action.busy} onClick={press}
                data-flx={format!("relay.panel.{}.{}", self.name, action.id)}>
                {action.label.clone()}
            </Button>
        }
    }

    fn row(self, row: &PanelRow) -> Node {
        let badge = row.badge.as_ref().map(|badge| {
            let class = match badge.tone {
                Tone::Good => styles::badgeGood,
                Tone::Bad => styles::fieldError,
                Tone::Muted => styles::listRowMeta,
            };
            jsx! { <span className={class}>{badge.text.clone()}</span> }
        });
        let meta = row.meta.clone().filter(|meta| !meta.is_empty());
        jsx! {
            <div key={row.id.clone()} className={styles::listRow}>
                <div className={styles::listRowMain}>
                    <span className={styles::listRowTitle}>{row.title.clone()}</span>
                    {meta.map(|meta| jsx! { <span className={styles::listRowMeta}>{meta}</span> })}
                </div>
                {badge}
                {row.actions.iter().map(|action| self.button(action, Some(row.id.clone()))).collect::<Vec<_>>()}
            </div>
        }
    }

    fn section(self, section: &PanelSection) -> Node {
        let blocks = section.blocks.iter().enumerate().map(|(at, block)| {
            jsx! { <Block key={format!("{at}-{}", block.kind())} block={block.clone()} /> }
        });
        let input = move |(field, value): (Str, Value)| {
            view::spawn(async move {
                let params = json!({"panel": self.name, "guild_id": self.guild, "field": field, "value": value});
                if let Err(refused) = relay::invoke::<Value>("panel.input", &params).await {
                    self.error.set(Some(refused));
                }
            });
        };
        let fields = section.fields.iter().map(|field| jsx! { <Field key={field.id().clone()} field={field.clone()} onInput={input} /> });
        let rows = section.rows.as_ref().filter(|rows| !rows.is_empty());
        // Restarting into a new version has its own button, which stays on every page.
        let actions = section.actions.iter().filter(|action| self.name != "updates" || !action.id.starts_with("restart_"));
        jsx! {
            <SettingsSection key={section.id.clone()} id={section.id.clone()} title={section.title.clone()} description={section.description.clone().into_node()}
                isAdvanced={section.advanced} defaultExpanded={!section.advanced}>
                <div className={styles::stack}>
                    {blocks.collect::<Vec<_>>()}
                    {fields.collect::<Vec<_>>()}
                    {rows.map(|rows| jsx! {
                        <div className={styles::list}>{rows.iter().map(|row| self.row(row)).collect::<Vec<_>>()}</div>
                    })}
                    {(!section.actions.is_empty()).then(|| jsx! {
                        <div className={styles::row}>{actions.map(|action| self.button(action, None)).collect::<Vec<_>>()}</div>
                    })}
                </div>
            </SettingsSection>
        }
    }
}

/// `tab_id`: the tab it stands on, for the banner about unsaved changes.
#[component]
pub fn RelayPanel(panel: &'static str, guild_id: Option<Id>, tab_id: &'static str) -> Node {
    let shown = Panel { name: panel, guild: guild_id, view: use_state(|| None), error: use_state(|| None), pending: use_state(|| None) };
    use_effect((panel, guild_id), move || {
        #[derive(Deserialize)]
        struct Told {
            panel: Str,
            #[serde(default)]
            guild_id: Option<Id>,
            view: PanelView,
        }
        shown.reload();
        let topic = relay::on_topic("panel", move |value| {
            if let Some(told) = Told::deserialize(value).ok().filter(|told| told.panel == panel && told.guild_id == guild_id) {
                shown.view.set(Some(Rc::new(told.view)));
            }
        });
        move || drop(topic)
    });
    let view = shown.view.get();
    let dirty = view.as_ref().is_some_and(|view| view.dirty);
    use_effect((dirty, shown.pending.get(), tab_id), move || {
        let act = move |action: &'static str| Callback::new(move |()| view::spawn(shown.act(action.into(), None, None)));
        unsaved_changes().set_unsaved_changes(tab_id, dirty);
        unsaved_changes().set_tab_data(tab_id, TabData {
            on_save: Some(act("save")),
            on_reset: Some(act("discard")),
            is_submitting: shown.pending.get().is_some_and(|pending| pending == "save"),
            ..TabData::default()
        });
        move || unsaved_changes().clear_unsaved_changes(tab_id)
    });
    if !relay::is_connected() {
        return super::not_connected("Not available");
    }
    let notice = view.as_ref().and_then(|view| view.notice.clone());
    jsx! {
        <SettingsTabContainer>
            <SettingsTabContent>
                {notice.map(|notice| jsx! { <WarningAlert title={notice.title}>{notice.text}</WarningAlert> })}
                {view.iter().flat_map(|view| &view.sections).map(|section| shown.section(section)).collect::<Vec<_>>()}
                <FieldError error={shown.error.get()} />
            </SettingsTabContent>
        </SettingsTabContainer>
    }
}
