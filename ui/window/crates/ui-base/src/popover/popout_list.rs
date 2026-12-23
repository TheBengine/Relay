// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/popover/PopoverPopouts.tsx: Popouts

use super::popout_shell::PopoutItem;
use super::schedule_floating_portal_sweep;
use crate::overlay::portal_host::scope_portal_host_to_document;
use crate::overlay::use_portal_host;
use crate::state::{layer_manager, popouts, LayerType};
use css::PopoverPopout as styles;
use view::prelude::*;
use view::web::Document;

/// Shows the popouts of one window; stands there once.
#[component]
pub fn Popouts(owner_document: Option<Document>) -> Node {
    let host = use_portal_host();
    let document = owner_document
        .or_else(|| host.as_ref().and_then(|host| host.owner_document()))
        .unwrap_or_else(dom::document);
    let host = scope_portal_host_to_document(host, &document);
    let all = popouts().in_document(&document);
    let top = all.last().map(|popout| popout.key.clone());
    let needs_backdrop = popouts().requires_backdrop(&document);
    let known = use_ref(Vec::<Str>::new);
    let keys: Vec<Str> = all.iter().map(|popout| popout.key.clone()).collect();
    use_effect((keys.clone(), document.clone()), with!((document) move || {
        let before = known.replace(keys.clone());
        for key in keys.iter().filter(|key| !before.contains(key)) {
            layer_manager().add_layer(LayerType::Popout, key, None, Some(document.clone()));
        }
        for key in before.iter().filter(|key| !keys.contains(key)) {
            layer_manager().remove_layer(LayerType::Popout, key);
        }
    }));
    use_effect((), move || {
        move || {
            known.get().iter().for_each(|key| layer_manager().remove_layer(LayerType::Popout, key));
            schedule_floating_portal_sweep();
        }
    });
    let on_backdrop = move |e: PointerEvent| {
        if e.pointer_type() == "mouse" && e.button() != 0 {
            return;
        }
        e.prevent_default();
        e.stop_propagation();
        popouts().close_all_for_document(&document);
    };
    let content = jsx! {
        <div className={styles::popouts} data-popouts-root="true" data-overlay-pass-through="true" data-flx="ui.popover.popouts.popouts">
            {needs_backdrop.then(|| jsx! {
                <div className={styles::backdrop} onPointerDown={on_backdrop} aria-hidden="true" data-flx="ui.popover.popouts.backdrop" />
            })}
            {all.into_iter().map(|popout| {
                let key = popout.key.clone();
                let (is_topmost, is_closing) = (top.as_ref() == Some(&key), popouts().is_closing(&key));
                jsx!(<PopoutItem key={key} popout={popout} isTopmost={is_topmost} isClosingRequested={is_closing} />)
            }).collect::<Vec<_>>()}
        </div>
    };
    match host {
        Some(host) => portal(content, &host),
        None => content,
    }
}
