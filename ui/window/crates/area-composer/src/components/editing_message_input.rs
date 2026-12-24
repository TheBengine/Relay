// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/EditingMessageInput.tsx

use super::message_character_counter::MessageCharacterCounter;
use crate::hooks::use_markdown_keybinds::use_markdown_keybinds;
use crate::lexical::lexical_rich_input::{LexicalRichInput, LexicalRichInputHandle};
use crate::textarea::textarea_button::TextareaButton;
use crate::utils::markdown_to_segment_utils::convert_markdown_to_segments;
use crate::utils::typed_emoji_shortcode_utils::resolve_typed_emoji_shortcodes;
use base::tr;
use css::EditingMessageInput as editing_styles;
use css::InputWrapper as wrapper_styles;
use css::TextareaInput as styles;
use editor::composer::composer_serialization::ComposerProjection;
use editor::core::wide::Wide;
use icons::{SmileyIcon, Weight};
use state::app::user_limits::get_max_message_length;
use state::component_bus::{self as bus, ExpressionTab, FocusTextarea};
use state::emoji::emoji_types::FlatEmoji;
use state::guild::guild_verification::VerificationFailureReason;
use state::slots::{self, ExpressionPicker};
use state::{guild_verification, message_edit, Channel, Message};
use std::rc::Rc;
use ui::i18n::Trans;
use ui_base::floating::Placement;
use ui_base::focus_ring::FocusRing;
use ui_base::popover::{PopoutAnimation, PopoutDefinition, PopoutRender};
use ui_base::state::{keyboard_mode, popouts};
use view::prelude::*;
use wasm_bindgen::JsCast;

/// Instead of a message's text while it is edited.
#[component]
pub fn EditingMessageInput(channel: Rc<Channel>, message: Rc<Message>, on_cancel: Callback<()>, on_submit: Callback<Str>) -> Node {
    let (channel_id, message_id) = (channel.id, message.id);
    let max_message_length = get_max_message_length() as i32;
    let initial = use_memo((), || {
        rx::untracked(|| {
            let known = message_edit().get_editing_content(channel_id, message_id);
            let known = known.or_else(|| message_edit().get_draft_content(message_id));
            let wire = Wide::from(&*known.unwrap_or_else(|| message.content.clone()));
            let (display, segments) = convert_markdown_to_segments(&wire, channel.guild_id, None);
            (wire, display, segments)
        })
    });
    let actual_content = use_state(|| initial.0.clone());
    let resolved = use_memo((actual_content.get(), channel.clone()), || {
        resolve_typed_emoji_shortcodes(&actual_content.get(), Some(&channel), None)
    });
    let rich_input = use_ref(|| None::<LexicalRichInputHandle>);
    let container = use_ref(|| None::<HtmlElement>);
    let editable = use_ref(|| None::<HtmlElement>);
    let trigger = use_ref(|| None::<HtmlElement>);
    let is_picker_open = use_state(|| false);
    let is_focused = use_state(|| false);
    use_markdown_keybinds(is_focused.get(), false);
    let timed_out = Some(VerificationFailureReason::TimedOut);
    let editing_disabled = channel.guild_id.is_some_and(|guild| guild_verification().get_failure_reason(guild) == timed_out);
    let popout_key = Str::from(format!("editing-expression-picker-{channel_id}"));
    let focus = move || {
        if let Some(input) = rich_input.get() {
            input.focus.call(());
        }
    };
    use_effect((), move || {
        let found = container.get().and_then(|container| container.query_selector("[data-channel-textarea]").ok().flatten());
        editable.set(found.and_then(|found| found.dyn_into().ok()));
        // It rests in memory for a while after this is gone, and would keep the whole page with it.
        move || editable.set(None)
    });
    let has_focused_initially = use_ref(|| false);
    use_effect(editing_disabled, with!((popout_key) move || {
        if !editing_disabled {
            if !has_focused_initially.replace(true) {
                // At once as well: a letter typed before the next frame would land in the channel's field.
                focus();
                view::next_frame(focus);
            }
            return;
        }
        let active = dom::document().active_element().and_then(|active| active.dyn_into::<HtmlElement>().ok());
        if let (Some(container), Some(active)) = (container.get(), active) {
            if container.contains(Some(&active)) {
                let _ = active.blur();
            }
        }
        popouts().request_close(&popout_key);
        is_picker_open.set(false);
    }));
    let save = use_latest(with!((resolved) move |(): ()| {
        if !editing_disabled && resolved.len() <= max_message_length {
            on_submit.call(resolved.text().into());
        }
    }));
    let toggle_picker = use_latest(move |(): ()| {
        let Some(trigger) = trigger.get().filter(|_| !editing_disabled) else { return };
        if rx::untracked(|| is_picker_open.get()) {
            popouts().request_close(&popout_key);
            is_picker_open.set(false);
            return;
        }
        let on_emoji_select = Callback::new(move |(picked, _): (Rc<FlatEmoji>, bool)| {
            rich_input.get().is_some_and(|input| input.insert_emoji.call(picked))
        });
        let render = move |PopoutRender { on_close, .. }: PopoutRender| {
            let on_emoji_select = on_emoji_select.clone();
            slots::EXPRESSION_PICKER.call(ExpressionPicker { channel: channel_id, only_emojis: true, on_emoji_select, on_close })
        };
        let mut popout = PopoutDefinition::new(popout_key.clone(), Placement::TOP_END, &trigger, render);
        popout.animation_type = PopoutAnimation::None;
        popout.offset_cross_axis = 16.0;
        popout.on_open = Some(Callback::new(move |(): ()| is_picker_open.set(true)));
        popout.on_close = Some(Callback::new(move |(): ()| is_picker_open.set(false)));
        popout.return_focus_ref = Some(editable.into());
        popouts().open(popout);
    });
    use_effect(editing_disabled, with!((toggle_picker) move || {
        let focusing = bus::FOCUS_TEXTAREA.subscribe(move |FocusTextarea { channel, enter_keyboard_mode }| {
            let is_meant = channel.is_none_or(|channel| channel == channel_id);
            if is_meant && !editing_disabled && rx::untracked(|| message_edit().is_editing(channel_id, message_id)) {
                if enter_keyboard_mode {
                    keyboard_mode().enter(true);
                }
                focus();
            }
        });
        let picker = bus::EDITING_EXPRESSION_PICKER_TAB_TOGGLE.subscribe(move |asked| {
            if asked == (channel_id, message_id, ExpressionTab::Emojis) {
                toggle_picker.call(());
            }
        });
        move || drop((focusing, picker))
    }));
    let on_key_down = with!((on_cancel) move |event: KeyboardEvent| {
        if event.key() == "Escape" && !event.shift_key() && !event.default_prevented() && !event.is_composing() {
            event.prevent_default();
            event.stop_propagation();
            on_cancel.call(());
        }
    });
    let on_change = move |ComposerProjection { wire, .. }: ComposerProjection| {
        message_edit().set_editing_content(channel_id, message_id, &wire.text());
        actual_content.set(wire);
    };
    let length = if editing_disabled { 0 } else { resolved.len() };
    let placeholder = if editing_disabled { tr!("You can't send messages in this channel.") } else { Str::EMPTY };
    jsx! {
        <>
            <FocusRing within={true} offset={-2} data-flx="channel.editing-message-input.focus-ring">
                <div ref={container} className={styles::textareaContainer} data-flx="channel.editing-message-input.textarea-container">
                    <div className={cx![styles::mainWrapperEditing, editing_disabled.then_some(wrapper_styles::disabled)]}
                        data-flx="channel.editing-message-input.main-wrapper-editing">
                        <div className={styles::contentAreaEditing} data-flx="channel.editing-message-input.content-area-editing">
                            <LexicalRichInput
                                initial_value={initial.1}
                                initial_segments={initial.2}
                                placeholder={placeholder}
                                disabled={editing_disabled}
                                channel={channel}
                                autocomplete_anchor={ElementRef::from(container)}
                                single_line={true}
                                max_wire_length={max_message_length}
                                class_name={editing_styles::editor}
                                aria_label={tr!("Edit message")}
                                rich_input_ref={rich_input}
                                on_change={on_change}
                                on_submit={save.clone()}
                                on_key_down={on_key_down}
                                on_focus={Callback::<()>::new(move |()| is_focused.set(true))}
                                on_blur={Callback::<()>::new(move |()| is_focused.set(false))}
                            />
                        </div>
                        <div className={styles::buttonContainerEditing} data-flx="channel.editing-message-input.button-container-editing">
                            <TextareaButton
                                button_ref={trigger}
                                icon={SmileyIcon::ICON}
                                icon_weight={Weight::Fill}
                                label={tr!("Emojis")}
                                is_selected={is_picker_open.get()}
                                compact={true}
                                disabled={editing_disabled}
                                data-expression-picker-tab="emojis"
                                onClick={move |_: MouseEvent| toggle_picker.call(())}
                                data-flx="channel.editing-message-input.textarea-button.set-expression-picker-open"
                            />
                        </div>
                    </div>
                    <MessageCharacterCounter current_length={i64::from(length)} max_length={i64::from(max_message_length)} />
                </div>
            </FocusRing>
            <div className={editing_styles::footer} data-flx="channel.editing-message-input.footer">
                <div data-flx="channel.editing-message-input.hints">
                    <Trans>"Escape to "</Trans>
                    <FocusRing offset={-2} data-flx="channel.editing-message-input.focus-ring--2">
                        <button type="button" className={editing_styles::footerLink} onClick={move |_: MouseEvent| on_cancel.call(())}
                            data-flx="channel.editing-message-input.button.cancel">
                            "cancel"
                        </button>
                    </FocusRing>
                    <div aria-hidden="true" className={editing_styles::separator} data-flx="channel.editing-message-input.separator" />
                    <Trans>"Enter to "</Trans>
                    <FocusRing offset={-2} enabled={!editing_disabled} data-flx="channel.editing-message-input.focus-ring--3">
                        <button type="button" className={editing_styles::footerLink} onClick={move |_: MouseEvent| save.call(())}
                            disabled={editing_disabled} data-flx="channel.editing-message-input.button.submit">
                            "save"
                        </button>
                    </FocusRing>
                </div>
            </div>
        </>
    }
}
