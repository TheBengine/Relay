// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/textarea/TextareaButtons.tsx

use super::textarea_button::TextareaButton;
use base::{texts, tr};
use css::{TextareaButtons as buttons_styles, TextareaInput as styles};
use icons::{GifIcon, IconRef, ImageSquareIcon, PaperPlaneRightIcon, SmileyIcon, StickerIcon};
use state::component_bus::ExpressionTab;
use state::input::keybind_commands::KeybindCommand;
use ui::keybind_hint::KeyCombo;
use view::prelude::*;

pub fn tab_name(tab: ExpressionTab) -> &'static str {
    match tab {
        ExpressionTab::Emojis => "emojis",
        ExpressionTab::Gifs => "gifs",
        ExpressionTab::Memes => "memes",
        ExpressionTab::Stickers => "stickers",
    }
}

/// Which of the buttons the person wants to see.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ShownButtons {
    pub gif: bool,
    pub memes: bool,
    pub stickers: bool,
    pub emoji: bool,
    pub send: bool,
}

fn picker_flx(tab: ExpressionTab) -> &'static str {
    match tab {
        ExpressionTab::Gifs => "channel.textarea.textarea-buttons.textarea-button.expression-picker-toggle",
        ExpressionTab::Memes => "channel.textarea.textarea-buttons.textarea-button.expression-picker-toggle--2",
        ExpressionTab::Stickers => "channel.textarea.textarea-buttons.textarea-button.expression-picker-toggle--3",
        ExpressionTab::Emojis => "channel.textarea.textarea-buttons.textarea-button.expression-picker-toggle--4",
    }
}

#[component]
pub fn TextareaButtons(
    disabled: bool,
    show_all_buttons: bool,
    shown: ShownButtons,
    expression_picker_open: bool,
    selected_tab: ExpressionTab,
    is_slowmode_active: bool,
    is_over_limit: bool,
    has_content: bool,
    has_attachments: bool,
    expression_picker_trigger_ref: Ref<Option<HtmlElement>>,
    invisible_expression_picker_trigger_ref: Ref<Option<HtmlElement>>,
    on_expression_picker_toggle: Callback<ExpressionTab>,
    on_submit: Callback,
) -> Node {
    if disabled {
        return Node::Empty;
    }
    let picker_button = |icon: IconRef, label: Str, tab: ExpressionTab, action: KeybindCommand, trigger: Option<Ref<Option<HtmlElement>>>| {
        let toggle = on_expression_picker_toggle.clone();
        jsx! {
            <TextareaButton icon={icon} label={label} buttonRef={trigger}
                isSelected={expression_picker_open && selected_tab == tab}
                onClick={move || toggle.call(tab)} data-expression-picker-tab={tab_name(tab)} keybindAction={action}
                data-flx={picker_flx(tab)} />
        }
    };
    let send_disabled = is_slowmode_active || is_over_limit || (!has_content && !has_attachments);
    let enter = KeyCombo { key: "Enter".into(), ..Default::default() };
    jsx! {
        <div className={cx![styles::buttonContainerDense, styles::sideButtonPadding]}
            data-flx="channel.textarea.textarea-buttons.button-container-dense">
            {(show_all_buttons && shown.gif).then(|| {
                picker_button(GifIcon::ICON, tr!(texts::GIFS), ExpressionTab::Gifs, KeybindCommand::ChatToggleGif, None)
            })}
            {(show_all_buttons && shown.memes).then(|| {
                picker_button(ImageSquareIcon::ICON, tr!(texts::MEDIA), ExpressionTab::Memes, KeybindCommand::ChatToggleSavedMedia, None)
            })}
            {(show_all_buttons && shown.stickers).then(|| {
                picker_button(StickerIcon::ICON, tr!(texts::STICKERS), ExpressionTab::Stickers, KeybindCommand::ChatToggleSticker, None)
            })}
            {shown.emoji.then(|| {
                let trigger = Some(expression_picker_trigger_ref);
                picker_button(SmileyIcon::ICON, tr!(texts::EMOJIS), ExpressionTab::Emojis, KeybindCommand::ChatToggleEmoji, trigger)
            })}
            <div ref={invisible_expression_picker_trigger_ref} className={buttons_styles::invisibleTrigger}
                data-flx="channel.textarea.textarea-buttons.div" />
            {shown.send.then(|| jsx! {
                <>
                    <div className={styles::divider} data-flx="channel.textarea.textarea-buttons.divider" />
                    <TextareaButton disabled={send_disabled} icon={PaperPlaneRightIcon::ICON} label={tr!("Send message")}
                        onClick={on_submit} keybindCombo={enter}
                        data-flx="channel.textarea.textarea-buttons.textarea-button.submit--2" />
                </>
            })}
        </div>
    }
}
