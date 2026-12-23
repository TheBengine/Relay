// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/hooks/useTextareaExpressionPicker.tsx

use base::Id;
use state::component_bus::{self as bus, ExpressionTab};
use state::emoji::emoji_types::FlatEmoji;
use state::slots::{self, ExpressionPicker};
use state::expression_picker;
use std::rc::Rc;
use ui_base::floating::Placement;
use ui_base::popover::{PopoutAnimation, PopoutDefinition, PopoutRender};
use ui_base::state::popouts;
use view::prelude::*;
use wasm_bindgen::JsCast;

use crate::textarea::textarea_buttons::tab_name;

#[derive(Clone)]
pub struct TextareaExpressionPickerOptions {
    pub channel_id: Id,
    /// The emoji and whether Shift was held; answers whether the picker stays as it is.
    pub on_emoji_select: Callback<(Rc<FlatEmoji>, bool), bool>,
    pub trigger: Ref<Option<HtmlElement>>,
    /// Stands in for the button when it is not shown.
    pub invisible_trigger: Ref<Option<HtmlElement>>,
    pub textarea: ElementRef,
    pub enabled: bool,
}

/// Whether it is open, and what a button for one of its pages does.
pub fn use_textarea_expression_picker(options: TextareaExpressionPickerOptions) -> (bool, Callback<ExpressionTab>) {
    let is_picker_open = use_state(|| false);
    let TextareaExpressionPickerOptions { channel_id, on_emoji_select, trigger, invisible_trigger, textarea, enabled } = options;
    let popout_key = Str::from(format!("expression-picker-{channel_id}"));
    let close = use_latest(with!((popout_key) move |(): ()| {
        popouts().request_close(&popout_key);
        expression_picker().close();
        is_picker_open.set(false);
    }));
    let open = use_latest(with!((popout_key, close) move |tab: ExpressionTab| {
        if !enabled {
            return;
        }
        let Some(trigger) = trigger.get().or_else(|| invisible_trigger.get()) else { return };
        expression_picker().open(channel_id, Some(tab));
        let mut popout = PopoutDefinition::new(
            popout_key.clone(),
            Placement::TOP_END,
            &trigger,
            with!((on_emoji_select) move |PopoutRender { on_close, .. }: PopoutRender| {
                let on_emoji_select = on_emoji_select.clone();
                slots::EXPRESSION_PICKER.call(ExpressionPicker { channel: channel_id, only_emojis: false, on_emoji_select, on_close })
            }),
        );
        popout.animation_type = PopoutAnimation::None;
        popout.offset_cross_axis = 16.0;
        popout.on_open = Some(Callback::new(move |(): ()| is_picker_open.set(true)));
        popout.on_close = Some(close.clone());
        // A click on another page's button changes the page instead.
        popout.on_close_request = Some(Callback::new(|event: Option<web_sys::Event>| {
            let target = event.and_then(|event| event.target()).and_then(|target| target.dyn_into::<web_sys::Element>().ok());
            let tab = target.and_then(|target| target.closest("[data-expression-picker-tab]").ok().flatten());
            let clicked = tab.and_then(|tab| tab.get_attribute("data-expression-picker-tab")).filter(|tab| !tab.is_empty());
            clicked.is_none_or(|clicked| clicked == tab_name(rx::untracked(|| expression_picker().selected_tab())))
        }));
        popout.return_focus_ref = Some(textarea.clone());
        popout.disable_backdrop = true;
        popouts().open(popout);
    }));
    let toggle = use_latest(with!((popout_key, open, close) move |tab: ExpressionTab| {
        if !enabled {
            return;
        }
        let (is_open, selected) = rx::untracked(|| (popouts().is_open(&popout_key), expression_picker().selected_tab()));
        match (is_open, selected == tab) {
            (true, true) => close.call(()),
            (true, false) => expression_picker().set_tab(tab),
            (false, _) => open.call(tab),
        }
    }));
    use_effect((channel_id, enabled), move || {
        if !enabled {
            close.call(());
            return None;
        }
        Some(rx::autorun(move || {
            let picker = expression_picker();
            let (is_open, channel, tab) = (picker.is_open(), picker.channel_id(), picker.selected_tab());
            if channel != Some(channel_id) {
                return;
            }
            let is_popout_open = popouts().is_open(&popout_key);
            rx::untracked(|| {
                if is_open && !is_popout_open {
                    open.call(tab);
                } else if !is_open && is_popout_open {
                    close.call(());
                }
            });
        }))
    });
    use_effect(
        channel_id,
        with!((toggle) move || bus::EXPRESSION_PICKER_TAB_TOGGLE.subscribe(move |(channel, tab)| {
            if channel == channel_id {
                toggle.call(tab);
            }
        })),
    );
    (is_picker_open.get(), toggle)
}
