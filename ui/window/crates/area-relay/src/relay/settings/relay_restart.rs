// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/settings/RelayRestart.ts

//! The button that restarts Relay into a new version. It belongs to no page:
//! it stays through sign-in and changes of server.

use crate::relay::state::flow_types::{FlowAction, FlowBlock, PanelView};
use css::RelayRestart as styles;
use host::relay;
use serde::Deserialize;
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::prelude::*;
use web::HtmlButtonElement;

struct Watch {
    button: HtmlButtonElement,
    revision: Cell<u32>,
    pending: Cell<bool>,
    current: RefCell<Option<PanelView>>,
}

pub fn watch_restart() {
    let Ok(button) = dom::document().create_element("button") else { return };
    let button: HtmlButtonElement = button.unchecked_into();
    button.set_type("button");
    button.set_class_name(styles::restart);
    let watch = Rc::new(Watch { button, revision: Cell::new(0), pending: Cell::new(false), current: RefCell::default() });

    Listener::new(&watch.button, "click", with!((watch) move |_: web::Event| watch.press())).forever();
    let told = relay::on_topic("panel", with!((watch) move |value| {
        #[derive(Deserialize)]
        struct Told {
            panel: Str,
            view: PanelView,
        }
        let Ok(told) = Told::deserialize(value) else { return };
        if told.panel == "updates" {
            watch.revision.set(watch.revision.get() + 1);
            watch.show(told.view);
        }
    }));
    std::mem::forget(told);
    view::spawn(async move {
        let asked = relay::invoke::<PanelView>("panel.get", &json!({"panel": "updates", "guild_id": null})).await;
        // Never overwrite a newer push with a late first answer.
        if let (Ok(view), 0) = (asked, watch.revision.get()) {
            watch.show(view);
        }
    });
}

impl Watch {
    fn action(&self) -> Option<FlowAction> {
        let current = self.current.borrow();
        let section = current.as_ref()?.sections.iter().find(|section| section.id == "relay-updates")?;
        section.actions.iter().find(|action| action.id.starts_with("restart_")).cloned()
    }

    fn show(&self, view: PanelView) {
        self.current.replace(Some(view));
        self.draw();
    }

    fn draw(&self) {
        let Some(restart) = self.action() else { return self.button.remove() };
        let current = self.current.borrow();
        let section = current.iter().flat_map(|view| &view.sections).find(|section| section.id == "relay-updates");
        let details: Vec<&str> = section
            .iter()
            .flat_map(|section| &section.blocks)
            .filter_map(|block| match block {
                FlowBlock::Error { text } | FlowBlock::Note { text } | FlowBlock::Text { text } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        self.button.set_text_content(Some(&restart.label));
        self.button.set_disabled(self.pending.get() || !restart.enabled);
        self.button.set_title(&details.join("\n"));
        if !self.button.is_connected() {
            let _ = dom::body().append_child(&self.button);
        }
    }

    fn press(self: &Rc<Self>) {
        let Some(restart) = self.action().filter(|restart| restart.enabled && !self.pending.get()) else { return };
        if let Some(confirm) = &restart.confirm {
            if !dom::window().confirm_with_message(&confirm.body).unwrap_or(false) {
                return;
            }
        }
        self.pending.set(true);
        self.button.set_disabled(true);
        let watch = self.clone();
        view::spawn(async move {
            let params = json!({"panel": "updates", "guild_id": null, "action": restart.id});
            if let Err(error) = relay::invoke::<serde_json::Value>("panel.action", &params).await {
                let _ = dom::window().alert_with_message(&error.message);
            }
            watch.pending.set(false);
            watch.draw();
        });
    }
}
