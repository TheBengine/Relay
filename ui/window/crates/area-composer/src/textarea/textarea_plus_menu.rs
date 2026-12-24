// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/textarea/TextareaPlusMenu.tsx

use base::{texts, tr};
use icons::{ChartBarHorizontalIcon, MicrophoneIcon, PaperclipIcon, ThreadChannelIcon, UploadSimpleIcon};
use state::input::keybind_commands::KeybindCommand;
use state::input_keybind;
use ui::action_menu::{CheckboxItem, MenuGroup, MenuItem, SubMenu};
use ui::keybind_hint::KeybindHint;
use ui_base::accessibility::{accessibility, AccessibilityPatch};
use ui_base::theme::rem_from_px;
use view::prelude::*;

fn customize() -> Node {
    let settings = accessibility();
    let item = |suffix: &str, label: Str, checked: bool, patch: fn(bool) -> AccessibilityPatch| jsx! {
        <CheckboxItem checked={checked} onCheckedChange={move |on: bool| accessibility().update_settings(patch(on))} closeOnChange={false}
            data-flx={format!("channel.textarea.textarea-plus-menu.checkbox-item{suffix}")}>
            {label}
        </CheckboxItem>
    };
    jsx! {
        <MenuGroup data-flx="channel.textarea.textarea-plus-menu.menu-group--2">
            {item("", tr!("Show GIFs button"), settings.show_gif_button(),
                |on| AccessibilityPatch { show_gif_button: Some(on), ..Default::default() })}
            {item("--2", tr!("Show media button"), settings.show_memes_button(),
                |on| AccessibilityPatch { show_memes_button: Some(on), ..Default::default() })}
            {item("--3", tr!("Show stickers button"), settings.show_stickers_button(),
                |on| AccessibilityPatch { show_stickers_button: Some(on), ..Default::default() })}
            {item("--4", tr!("Show emoji button"), settings.show_emoji_button(),
                |on| AccessibilityPatch { show_emoji_button: Some(on), ..Default::default() })}
            {item("--5", tr!("Show send button"), settings.show_message_send_button(),
                |on| AccessibilityPatch { show_message_send_button: Some(on), ..Default::default() })}
        </MenuGroup>
    }
}

#[component]
pub fn TextareaPlusMenu(
    on_upload_file: Callback,
    can_attach_files: bool,
    can_send_messages: bool,
    /// Something is written that may be sent as a file.
    has_text_content: bool,
    on_upload_as_file: Callback,
    on_send_voice_message: Option<Callback>,
    on_create_thread: Option<Callback>,
    on_create_poll: Option<Callback>,
) -> Node {
    let upload_hint = if !can_send_messages {
        Some(tr!(texts::CANNOT_SEND_MESSAGES_IN_CHANNEL))
    } else {
        (!can_attach_files).then(|| tr!("You can't upload files in this channel."))
    };
    let cannot_upload = upload_hint.is_some();
    let hint = |hint: &Option<Str>| hint.clone().map_or(Node::Empty, IntoNode::into_node);
    let voice_combo = input_keybind().get_by_action(KeybindCommand::ChatSendVoiceMessage).combo;
    let voice_hint = match &upload_hint {
        None if voice_combo.has_key() => jsx! { <KeybindHint combo={voice_combo} /> },
        upload_hint => hint(upload_hint),
    };
    jsx! {
        <MenuGroup data-flx="channel.textarea.textarea-plus-menu.menu-group">
            <MenuItem icon={jsx! { <PaperclipIcon weight="bold" data-flx="channel.textarea.textarea-plus-menu.paperclip-icon" /> }}
                onClick={on_upload_file} disabled={cannot_upload} hint={hint(&upload_hint)}
                data-flx="channel.textarea.textarea-plus-menu.menu-item.upload-file">
                {tr!("Upload file")}
            </MenuItem>
            {has_text_content.then(|| jsx! {
                <MenuItem icon={jsx! { <UploadSimpleIcon data-flx="channel.textarea.textarea-plus-menu.upload-simple-icon" /> }}
                    onClick={on_upload_as_file} disabled={cannot_upload} hint={hint(&upload_hint)}
                    data-flx="channel.textarea.textarea-plus-menu.menu-item.upload-as-file">
                    {tr!("Upload your message as a file")}
                </MenuItem>
            })}
            {on_create_thread.map(|create| jsx! {
                <MenuItem icon={jsx! { <ThreadChannelIcon size={rem_from_px(20)} /> }} onClick={create}
                    data-flx="channel.textarea.textarea-plus-menu.menu-item.create-thread">
                    {tr!("Create thread")}
                </MenuItem>
            })}
            {on_create_poll.map(|create| jsx! {
                <MenuItem icon={jsx! { <ChartBarHorizontalIcon weight="fill" data-flx="channel.textarea.textarea-plus-menu.chart-bar-horizontal-icon" /> }}
                    onClick={create} disabled={!can_send_messages}
                    hint={(!can_send_messages).then(|| tr!(texts::CANNOT_SEND_MESSAGES_IN_CHANNEL)).map_or(Node::Empty, IntoNode::into_node)}
                    data-flx="channel.textarea.textarea-plus-menu.menu-item.create-poll">
                    {tr!(texts::CREATE_POLL)}
                </MenuItem>
            })}
            {on_send_voice_message.map(|send| jsx! {
                <MenuItem icon={jsx! { <MicrophoneIcon weight="bold" data-flx="channel.textarea.textarea-plus-menu.microphone-icon" /> }}
                    onClick={send} disabled={cannot_upload} hint={voice_hint}
                    data-flx="channel.textarea.textarea-plus-menu.menu-item.send-voice-message">
                    {tr!("Send voice message")}
                </MenuItem>
            })}
            <SubMenu label={tr!("Customise")} render={|(): ()| customize()}
                data-flx="channel.textarea.textarea-plus-menu.menu-item-submenu" />
        </MenuGroup>
    }
}
