// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/modals/ForwardModal.tsx

use super::forward_default_destinations::{ForwardDestination, MAX_FORWARD_DESTINATIONS};
use super::forward_destination_icon::forward_destination_icon;
use super::forward_message_preview::ForwardMessagePreview;
use super::use_forward_destinations::{use_forward_destinations, ForwardDestinationOption};
use super::MediaSelection;
use crate::components::message_character_counter::MessageCharacterCounter;
use crate::lexical::lexical_rich_input::{LexicalRichInput, LexicalRichInputHandle};
use base::wire::{Field, MessageReference};
use base::{tr, Id};
use css::{ForwardModal as styles, SelectorModalStyles as selector};
use editor::composer::blockquote_lines::drop_trailing_empty_blockquote_lines;
use editor::composer::composer_serialization::ComposerProjection;
use editor::core::wide::Wide;
use editor::composer::markdown_spans::DEFAULT_COMPOSER_MARKDOWN_FLAGS;
use host::http::Error;
use host::log::Logger;
use icons::{MagnifyingGlassIcon, SmileyIcon, Weight};
use state::app::user_limits::get_max_message_length;
use state::channel::private_channel_commands;
use state::emoji::emoji_types::FlatEmoji;
use state::messaging::channel_textarea_focus_utils::focus_channel_textarea_after_navigation;
use state::messaging::dm_action_error::show_dm_action_error_modal;
use state::messaging::message_commands;
use state::navigation::navigation::NavigationMode;
use state::navigation::navigation_commands;
use state::slots::{self, ExpressionPicker};
use state::user::account_limit_utils::{block_if_account_limited, show_account_limited_modal};
use state::{channel_chat_reveal, channels, users, Channel, Message};
use std::rc::Rc;
use ui::checkbox::Checkbox;
use ui::commands::{modal_commands, toast_commands};
use ui::components::form::Input;
use ui::dialogs::alerts::show_generic_error_modal;
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant, FocusRing};
use ui_base::floating::Placement;
use ui_base::popover::{Popout, PopoutAnimation, PopoutRender};
use ui_base::scroller::Scroller;
use view::prelude::*;

const LOGGER: Logger = Logger::new("ForwardModal");

async fn open_destinations(destinations: &[ForwardDestination]) -> Result<Vec<Id>, Error> {
    let mut channel_ids = Vec::with_capacity(destinations.len());
    for destination in destinations {
        channel_ids.push(match destination {
            ForwardDestination::Channel(id) => *id,
            ForwardDestination::User(id) => private_channel_commands::ensure_dm_channel(*id).await?,
        });
    }
    Ok(channel_ids)
}

fn comment_notice(options: &[ForwardDestinationOption]) -> Option<Str> {
    let enabled: Vec<_> = options.iter().filter(|option| option.slowmode_enabled).collect();
    let active: Vec<_> = options.iter().filter(|option| option.is_slowmode_active()).collect();
    match (&enabled[..], &active[..]) {
        ([], []) => None,
        ([one], _) => Some(tr!(
            "Comments are disabled because slowmode is on in {forwardChannelDisplayName}. The comment would be blocked by slowmode right after the forward.",
            forwardChannelDisplayName = &one.display_name
        )),
        ([], [one]) => {
            Some(tr!("Waiting for slowmode in {forwardChannelDisplayName} to expire.", forwardChannelDisplayName = &one.display_name))
        }
        ([], _) => Some(tr!("Waiting for slowmode in one or more selected channels to expire.")),
        _ => Some(tr!(
            "Comments are disabled because one or more selected channels have slowmode on. The comment would be blocked by slowmode right after the forward."
        )),
    }
}

fn show_too_long() {
    show_generic_error_modal(Some(tr!("Message is too long")), tr!("Shorten the message and try again."));
}

fn go_to(channel_id: Id) {
    let Some(channel) = rx::untracked(|| channels().get_channel(channel_id)) else { return };
    channel_chat_reveal().request(channel_id);
    navigation_commands::select_channel(channel.guild_id, Some(channel_id), None, NavigationMode::Push);
    focus_channel_textarea_after_navigation(channel_id);
}

struct Sending {
    destinations: Vec<ForwardDestination>,
    reference: MessageReference,
    comment: Option<String>,
    skip_navigation: bool,
    on_success: Option<Callback<bool>>,
}

async fn send(asked: Sending) -> Result<(), Error> {
    let channel_ids = open_destinations(&asked.destinations).await?;
    if !message_commands::forward(&channel_ids, asked.reference, asked.comment.as_deref()).await {
        if rx::untracked(|| users().current_user()).is_some_and(|user| user.is_account_limited()) {
            show_account_limited_modal(None);
        }
        return Ok(());
    }
    toast_commands::success(tr!("Message forwarded"));
    modal_commands::pop();
    let goes_there = !asked.skip_navigation && channel_ids.len() == 1;
    if let Some(on_success) = &asked.on_success {
        on_success.call(goes_there);
    }
    if let Some(channel_id) = channel_ids.first().filter(|_| goes_there) {
        go_to(*channel_id);
    }
    Ok(())
}

fn destination_row(option: &ForwardDestinationOption, is_selected: bool, is_full: bool, toggle: Callback<ForwardDestination>) -> Node {
    let is_disabled = !is_selected && (is_full || option.disable_reason.is_some());
    let secondary = option.disable_reason.clone().or_else(|| option.detail.clone());
    let destination = option.destination;
    let class_name =
        cx![selector::itemButton, (is_selected, selector::itemButtonSelected), (is_disabled, selector::itemButtonDisabled)];
    jsx! {
        <FocusRing key={destination.key()} offset={-2.0} enabled={!is_disabled} data-flx="messaging.forward-modal.focus-ring">
            <button type="button" onClick={move |_: MouseEvent| toggle.call(destination)} disabled={is_disabled} aria-pressed={is_selected}
                className={class_name} data-flx="messaging.forward-modal.button">
                <div className={selector::itemContent} data-flx="messaging.forward-modal.div--5">
                    {forward_destination_icon(option)}
                    <div className={selector::itemInfo} data-flx="messaging.forward-modal.div--6">
                        <span className={selector::itemName} data-flx="messaging.forward-modal.span">{option.display_name.clone()}</span>
                        {secondary.map(|text| jsx! {
                            <span className={selector::itemSecondary} data-flx="messaging.forward-modal.span--2">{text}</span>
                        })}
                    </div>
                </div>
                <div className={selector::itemAction} data-flx="messaging.forward-modal.div--7">
                    <Checkbox checked={is_selected} disabled={is_disabled} aria-hidden={true} data-flx="messaging.forward-modal.checkbox" />
                </div>
            </button>
        </FocusRing>
    }
}

#[component]
fn EmojiButton(channel_id: Id, disabled: bool, rich_input: Ref<Option<LexicalRichInputHandle>>) -> Node {
    let is_open = use_state(|| false);
    let focus = move || {
        if let Some(input) = rich_input.get() {
            input.focus.call(());
        }
    };
    let render = move |PopoutRender { on_close, .. }: PopoutRender| {
        let close = on_close.clone();
        let on_emoji_select = Callback::new(move |(emoji, shift): (Rc<FlatEmoji>, bool)| {
            let did_insert = rich_input.get().is_some_and(|input| input.insert_emoji.call(emoji));
            if did_insert {
                focus();
                if !shift {
                    close.call(());
                }
            }
            did_insert
        });
        slots::EXPRESSION_PICKER.call(ExpressionPicker { channel: channel_id, only_emojis: true, on_emoji_select, on_close })
    };
    let on_close = move || {
        is_open.set(false);
        focus();
    };
    jsx! {
        <Popout position={Placement::TOP_END} animationType={PopoutAnimation::None} offsetMainAxis={8.0} offsetCrossAxis={0.0}
            onOpen={move || is_open.set(true)} onClose={on_close} render={render}>
            <FocusRing offset={-2.0} data-flx="messaging.forward-modal.focus-ring--3">
                <button type="button" disabled={disabled}
                    className={cx![styles::emojiPickerButton, (is_open.get(), styles::emojiPickerButtonActive)]}
                    aria-label={tr!("Open emoji picker")} aria-haspopup="dialog" aria-expanded={is_open.get()}
                    data-flx="messaging.forward-modal.button--2">
                    <SmileyIcon className={styles::emojiIcon} weight={Weight::Fill} data-flx="messaging.forward-modal.smiley-icon--2" />
                </button>
            </FocusRing>
        </Popout>
    }
}

/// `on_forward_success` hears whether the window goes to where it was sent.
#[component]
pub fn ForwardModal(
    message: Rc<Message>,
    source_channel: Option<Rc<Channel>>,
    media_selection: MediaSelection,
    on_forward_success: Option<Callback<bool>>,
) -> Node {
    let found = use_forward_destinations(&message, &media_selection);
    let filter_text = found.filter_text;
    let comment = use_state(Wide::default);
    let is_forwarding = use_state(|| false);
    let search_input = use_ref(|| None::<HtmlElement>);
    let container = use_ref(|| None::<HtmlElement>);
    let rich_input = use_ref(|| None::<LexicalRichInputHandle>);
    let notice_id = use_id();
    let max_length = get_max_message_length() as i32;
    let is_unfiltered = filter_text.get().is_empty();
    use_effect(filter_text.get(), move || {
        if let Some(input) = search_input.get().filter(|_| is_unfiltered) {
            let _ = input.focus();
        }
    });
    let length = comment.with(Wide::len);
    let is_over_limit = length > max_length;
    let is_send_blocked = found.selected_options.iter().any(ForwardDestinationOption::is_slowmode_active);
    let is_comment_disabled = found.selected_options.iter().any(|option| option.slowmode_enabled);
    let notice = comment_notice(&found.selected_options);
    let selected_count = found.selected.len();
    let destinations = found.selected.clone();
    let forward = use_latest(with!((message, media_selection) move |skip_navigation: bool| {
        if destinations.is_empty() || block_if_account_limited() || rx::untracked(|| is_forwarding.get()) || is_send_blocked {
            return;
        }
        if !is_comment_disabled && is_over_limit {
            return show_too_long();
        }
        is_forwarding.set(true);
        let text = rx::untracked(|| comment.get()).text().trim().to_owned();
        let source = source_channel.clone().or_else(|| rx::untracked(|| channels().get_channel(message.channel_id)));
        let guild_id = source.and_then(|channel| channel.guild_id).or(message.guild_id);
        let MediaSelection { attachment_ids, embed_indices } = media_selection.clone();
        let indices = embed_indices.map(|indices| indices.into_iter().map(|index| index as u32).collect());
        let asked = Sending {
            destinations: destinations.clone(),
            reference: MessageReference {
                message_id: Field::Is(message.id),
                channel_id: message.channel_id,
                guild_id: guild_id.map_or(Field::Null, Field::Is),
                attachment_ids: attachment_ids.map_or(Field::Absent, Field::Is),
                embed_indices: indices.map_or(Field::Absent, Field::Is),
                ..Default::default()
            },
            comment: Some(text).filter(|text| !is_comment_disabled && !text.is_empty()),
            skip_navigation,
            on_success: on_forward_success.clone(),
        };
        view::spawn(async move {
            if let Err(error) = send(asked).await {
                LOGGER.error(format!("Failed to forward message: {error}"));
                if error.code.is_some() {
                    show_dm_action_error_modal(&error);
                } else {
                    let text = tr!("We couldn't forward the message at this time.");
                    show_generic_error_modal(Some(tr!("Failed to forward message")), text);
                }
            }
            is_forwarding.set(false);
        });
    }));
    let is_full = selected_count >= MAX_FORWARD_DESTINATIONS;
    let list = if found.options.is_empty() {
        jsx! { <div className={selector::emptyState} data-flx="messaging.forward-modal.div--3">{tr!("No channels found")}</div> }
    } else {
        let row = |option: &ForwardDestinationOption| {
            destination_row(option, found.selected.contains(&option.destination), is_full, found.toggle.clone())
        };
        let rows: Vec<_> = found.options.iter().map(row).collect();
        jsx! { <div className={selector::itemList} data-flx="messaging.forward-modal.div--4">{rows}</div> }
    };
    let placeholder =
        if is_comment_disabled { tr!("Comments are unavailable while slowmode is on.") } else { tr!("Add a comment (optional)") };
    let input_class = cx![
        styles::messageInputContainer,
        (is_comment_disabled, styles::messageInputContainerDisabled),
        (notice.is_some(), styles::messageInputContainerWithNotice),
        (f64::from(length) > f64::from(max_length) * 0.8, styles::messageInputContainerWithCounter)
    ];
    let on_change = move |ComposerProjection { wire, .. }: ComposerProjection| {
        comment.set(drop_trailing_empty_blockquote_lines(&wire, DEFAULT_COMPOSER_MARKDOWN_FLAGS));
    };
    let submit = with!((forward) move |(): ()| forward.call(false));
    let is_send_disabled =
        selected_count == 0 || is_forwarding.get() || is_send_blocked || (!is_comment_disabled && is_over_limit);
    jsx! {
        <modal::Root size={ModalSize::Small} centered={true} className={selector::selectorRoot} initialFocusRef={search_input}
            data-flx="messaging.forward-modal.modal-root">
            <modal::Header title={tr!("Forward message")} data-flx="messaging.forward-modal.modal-header">
                <div className={selector::headerSearch} data-flx="messaging.forward-modal.div">
                    <Input ref={search_input} type="text" value={filter_text.get()}
                        onChange={move |event: InputEvent| filter_text.set(event.value().into())}
                        placeholder={tr!("Search")} aria-label={tr!("Search")} maxLength={100}
                        leftIcon={jsx! {
                            <MagnifyingGlassIcon className={selector::searchIcon} weight={Weight::Bold}
                                data-flx="messaging.forward-modal.magnifying-glass-icon" />
                        }}
                        className={selector::headerSearchInput} data-flx="messaging.forward-modal.input.set-search-query.text" />
                </div>
            </modal::Header>
            <modal::Content no_padding={true} className={selector::selectorContent}
                data-flx="messaging.forward-modal.modal-content">
                <div className={selector::listContainer} data-flx="messaging.forward-modal.div--2">
                    <Scroller className={selector::scroller} key="forward-modal-channel-list-scroller" fade={false}
                        data-flx="messaging.forward-modal.scroller">
                        {list}
                    </Scroller>
                </div>
            </modal::Content>
            <div className={styles::footerSection} data-flx="messaging.forward-modal.div--8">
                <ForwardMessagePreview message={message.clone()} media_selection={media_selection}
                    embed_channel={found.composer_channel.clone()} />
                <FocusRing within={true} ringTarget={container} offset={-2.0} enabled={!is_comment_disabled}
                    data-flx="messaging.forward-modal.focus-ring">
                    <div ref={container} className={input_class} data-flx="messaging.forward-modal.div--9">
                        <LexicalRichInput rich_input_ref={rich_input} class_name={styles::richInput} channel={found.composer_channel}
                            disabled={is_comment_disabled} submit_on_enter={true} form_size={true}
                            autocomplete_anchor={ElementRef::from(container)} max_length={max_length}
                            on_exceed_max_length={Callback::<()>::new(|()| show_too_long())}
                            aria_label={tr!("Add a comment (optional)")} aria_described_by={notice.is_some().then(|| notice_id.clone())}
                            placeholder={placeholder} on_change={on_change} on_submit={submit} />
                        <MessageCharacterCounter current_length={i64::from(length)} max_length={i64::from(max_length)} />
                        {notice.map(|text| jsx! {
                            <div id={notice_id} className={styles::slowmodeNotice} data-flx="messaging.forward-modal.div--10">{text}</div>
                        })}
                        <div className={styles::messageInputActions} data-flx="messaging.forward-modal.div--12">
                            <EmojiButton channel_id={message.channel_id} disabled={is_comment_disabled} rich_input={rich_input} />
                        </div>
                    </div>
                </FocusRing>
            </div>
            <modal::Footer data-flx="messaging.forward-modal.modal-footer">
                <Button variant={ButtonVariant::Secondary} onClick={|_: MouseEvent| modal_commands::pop()}
                    data-flx="messaging.forward-modal.button.pop">
                    {tr!("Cancel")}
                </Button>
                <Button onClick={move |event: MouseEvent| forward.call(event.shift_key())} disabled={is_send_disabled}
                    data-flx="messaging.forward-modal.button.forward">
                    {tr!("Send ({selectedCount}/{selectionLimit})", selectedCount = selected_count, selectionLimit = MAX_FORWARD_DESTINATIONS)}
                </Button>
            </modal::Footer>
        </modal::Root>
    }
}
