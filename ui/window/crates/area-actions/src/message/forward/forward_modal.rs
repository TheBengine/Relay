// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/modals/ForwardModal.tsx and ForwardModalUtils.ts

use super::forward_default_destinations::ForwardDestination;
use super::forward_destination_icon::ForwardDestinationIcon;
use super::forward_destination_selection::MAX_FORWARD_DESTINATIONS;
use super::forward_message_preview::ForwardMessagePreview;
use super::relay_forward_notice::{RelayForwardNotice, RelayForwardProgress};
use super::use_forward_destinations::{use_forward_destinations, ForwardDestinationOption, ForwardDestinations};
use super::ForwardMediaSelection;
use host::log::Logger;
use base::wire::{Field, MessageReference};
use base::{tr, Id};
use css::{ForwardModal as modal_styles, SelectorModalStyles as selector_styles};
use host::http::Error;
use icons::{MagnifyingGlassIcon, SmileyIcon};
use state::app::user_limits::get_max_message_length;
use state::channel::private_channel_commands::ensure_dm_channel;
use state::emoji::emoji_types::FlatEmoji;
use state::messaging::channel_textarea_focus_utils::focus_channel_textarea_after_navigation;
use state::messaging::message_commands;
use state::navigation::navigation_commands::select_channel;
use state::navigation::navigation::NavigationMode;
use state::slots::{self, ExpressionPicker, MessageForward, RichInputHandle};
use state::user::account_limit_utils::{block_if_account_limited, show_account_limited_modal};
use state::{channel_chat_reveal, channels, users, Channel, Message};
use std::rc::Rc;
use ui::checkbox::Checkbox;
use ui::commands::{modal_commands, toast_commands};
use ui::components::form::Input;
use ui::dialogs::alerts::{show_dm_action_error_modal, show_generic_error_modal};
use ui::dialogs::{modal, ModalSize};
use ui::state::{ToastProps, ToastType};
use ui::{Button, ButtonVariant, Trans};
use ui_base::floating::Placement;
use ui_base::focus_ring::FocusRing;
use ui_base::popover::{Popout, PopoutAnimation, PopoutRender};
use ui_base::scroller::Scroller;
use view::prelude::*;

const LOGGER: Logger = Logger::new("ForwardModal");

/// For [`slots::FORWARD_MESSAGE`].
pub fn open_forward_modal(asked: MessageForward) {
    let is_signed_in = rx::untracked(|| users().current_user()).is_some();
    if asked.message.is_client_system_message() || !is_signed_in || block_if_account_limited() {
        return;
    }
    modal_commands::push(move || jsx! { <ForwardModal asked={asked.clone()} /> });
}

async fn open_forward_destinations(destinations: &[ForwardDestination]) -> Result<Vec<Id>, Error> {
    let mut channel_ids = Vec::new();
    for destination in destinations {
        channel_ids.push(match *destination {
            ForwardDestination::Channel(id) => id,
            ForwardDestination::User(id) => ensure_dm_channel(id).await?,
        });
    }
    Ok(channel_ids)
}

fn resolve_notice(options: &[ForwardDestinationOption]) -> Option<Str> {
    let enabled: Vec<_> = options.iter().filter(|option| option.slowmode_enabled).collect();
    match enabled.as_slice() {
        [] => None,
        [one] => Some(tr!(
            "Comments are disabled because slowmode is on in {forwardChannelDisplayName}. The comment would be blocked by slowmode right after the forward.",
            forwardChannelDisplayName = one.display_name.clone(),
        )),
        _ => Some(tr!("Comments are disabled because one or more selected channels have slowmode on. The comment would be blocked by slowmode right after the forward.")),
    }
}

fn show_too_long() {
    show_generic_error_modal(Some(tr!("Message is too long")), tr!("Shorten the message and try again."));
}

fn go_to(channel_id: Id) {
    let Some(channel) = rx::untracked(|| channels().get_channel(channel_id)) else { return };
    channel_chat_reveal().request(channel_id);
    select_channel(channel.guild_id, Some(channel_id), None, NavigationMode::Push);
    focus_channel_textarea_after_navigation(channel_id);
}

/// Sends it on its way. Whether it goes to the place afterwards is told to `on_success`.
async fn forward(asked: MessageForward, selected: Vec<ForwardDestination>, comment: Option<Str>, skip_navigation: bool) {
    let message = &asked.message;
    let source = asked.source_channel.clone().or_else(|| rx::untracked(|| channels().get_channel(message.channel_id)));
    let guild_id = source.and_then(|channel| channel.guild_id).or(message.guild_id);
    let selection = selection_of(&asked);
    let reference = MessageReference {
        message_id: Field::Is(message.id),
        channel_id: message.channel_id,
        guild_id: guild_id.map_or(Field::Absent, Field::Is),
        attachment_ids: selection.attachment_ids.map_or(Field::Absent, Field::Is),
        embed_indices: selection.embed_indices.map_or(Field::Absent, |indices| Field::Is(indices.into_iter().map(|index| index as u32).collect())),
        ..Default::default()
    };
    let channel_ids = match open_forward_destinations(&selected).await {
        Ok(channel_ids) => channel_ids,
        Err(error) => {
            LOGGER.error(format!("Failed to forward message: {error}"));
            match error.code.as_deref() {
                Some(code) => show_dm_action_error_modal(Some(code), error.message.clone()),
                None => show_generic_error_modal(Some(tr!("Failed to forward message")), tr!("We couldn't forward the message at this time.")),
            }
            return;
        }
    };
    if !message_commands::forward(&channel_ids, reference, comment.as_deref()).await {
        if rx::untracked(|| users().current_user()).is_some_and(|me| me.is_account_limited()) {
            show_account_limited_modal(None);
        }
        return;
    }
    toast_commands::create_toast(ToastProps::new(ToastType::Success, jsx! { <Trans>{tr!("Message forwarded")}</Trans> }));
    modal_commands::pop();
    let goes_there = channel_ids.first().filter(|_| !skip_navigation && channel_ids.len() == 1);
    if let Some(on_success) = &asked.on_success {
        on_success.call(goes_there.is_some());
    }
    if let Some(channel_id) = goes_there {
        go_to(*channel_id);
    }
}

fn selection_of(asked: &MessageForward) -> ForwardMediaSelection {
    let (attachments, embeds) = (&asked.attachment_ids, &asked.embed_indices);
    ForwardMediaSelection {
        attachment_ids: (!attachments.is_empty()).then(|| attachments.clone()),
        embed_indices: (!embeds.is_empty()).then(|| embeds.clone()),
    }
}

#[component]
fn DestinationRow(option: ForwardDestinationOption, is_selected: bool, is_full: bool, on_toggle: Callback<ForwardDestination>) -> Node {
    let is_disabled = !is_selected && (is_full || option.disable_reason.is_some());
    let secondary = option.disable_reason.clone().or_else(|| option.detail.clone());
    let destination = option.destination;
    let look = cx![
        selector_styles::itemButton,
        (is_selected, selector_styles::itemButtonSelected),
        (is_disabled, selector_styles::itemButtonDisabled),
    ];
    jsx! {
        <FocusRing offset={-2.0} enabled={!is_disabled} data-flx="messaging.forward-modal.focus-ring">
            <button type="button" onClick={move || on_toggle.call(destination)} disabled={is_disabled}
                aria-pressed={if is_selected { "true" } else { "false" }} className={look} data-flx="messaging.forward-modal.button">
                <div className={selector_styles::itemContent} data-flx="messaging.forward-modal.div--5">
                    <ForwardDestinationIcon option={option.clone()} />
                    <div className={selector_styles::itemInfo} data-flx="messaging.forward-modal.div--6">
                        <span className={selector_styles::itemName} data-flx="messaging.forward-modal.span">{&option.display_name}</span>
                        {secondary.map(|text| jsx! {
                            <span className={selector_styles::itemSecondary} data-flx="messaging.forward-modal.span--2">{text}</span>
                        })}
                    </div>
                </div>
                <div className={selector_styles::itemAction} data-flx="messaging.forward-modal.div--7">
                    <Checkbox checked={is_selected} disabled={is_disabled} aria-hidden="true" data-flx="messaging.forward-modal.checkbox" />
                </div>
            </button>
        </FocusRing>
    }
}

/// The optional words that go with it. `notice`: why there can be none, or why nothing can be sent yet.
#[component]
fn Comment(
    channel: Option<Rc<Channel>>,
    message_channel: Id,
    text: State<Str>,
    disabled: bool,
    notice: Option<Str>,
    on_submit: Callback<()>,
) -> Node {
    let container = use_ref(|| None::<HtmlElement>);
    let rich_input = use_ref(|| None::<RichInputHandle>);
    let is_picking = use_state(|| false);
    let notice_id = use_id();
    let max_length = get_max_message_length() as i32;
    let has_counter = f64::from(length_of(&text.get())) > f64::from(max_length) * 0.8;
    let focus = move || {
        if let Some(handle) = rich_input.get() {
            handle.focus.call(());
        }
    };
    let picker = move |PopoutRender { on_close, .. }: PopoutRender| {
        let close = on_close.clone();
        let select = move |(emoji, shift): (Rc<FlatEmoji>, bool)| {
            let did_insert = rich_input.get().is_some_and(|handle| handle.insert_emoji.call(emoji));
            if did_insert {
                focus();
            }
            if did_insert && !shift {
                close.run();
            }
            did_insert
        };
        slots::EXPRESSION_PICKER.call(ExpressionPicker { channel: message_channel, only_emojis: true, on_emoji_select: Callback::new(select), on_close })
    };
    let look = cx![
        modal_styles::messageInputContainer,
        (disabled, modal_styles::messageInputContainerDisabled),
        (notice.is_some(), modal_styles::messageInputContainerWithNotice),
        (has_counter, modal_styles::messageInputContainerWithCounter),
    ];
    let input = slots::COMMENT_INPUT.call(slots::CommentInput {
        channel,
        disabled,
        class_name: modal_styles::richInput.into(),
        autocomplete_anchor: container.into(),
        max_length,
        on_exceed_max_length: Callback::new(|()| show_too_long()),
        aria_label: tr!("Add a comment (optional)"),
        aria_described_by: notice.as_ref().map(|_| notice_id.clone()),
        placeholder: if disabled { tr!("Comments are unavailable while slowmode is on.") } else { tr!("Add a comment (optional)") },
        handle: rich_input,
        on_change: Callback::new(move |now| text.set(now)),
        on_submit,
    });
    jsx! {
        <FocusRing within ringTarget={container} offset={-2.0} enabled={!disabled} data-flx="messaging.forward-modal.focus-ring">
            <div ref={container} className={look} data-flx="messaging.forward-modal.div--9">
                {input}
                {notice.map(|notice| jsx! {
                    <div id={notice_id} className={modal_styles::slowmodeNotice} data-flx="messaging.forward-modal.div--10">{notice}</div>
                })}
                <div className={modal_styles::messageInputActions} data-flx="messaging.forward-modal.div--12">
                    <Popout position={Placement::TOP_END} animationType={PopoutAnimation::None} offsetMainAxis={8.0} offsetCrossAxis={0.0}
                        onOpen={move || is_picking.set(true)} onClose={move || { is_picking.set(false); focus(); }} render={picker}>
                        <FocusRing offset={-2.0} data-flx="messaging.forward-modal.focus-ring--3">
                            <button type="button" disabled={disabled} aria-label={tr!("Open emoji picker")} aria-haspopup="dialog"
                                className={cx![modal_styles::emojiPickerButton, (is_picking.get(), modal_styles::emojiPickerButtonActive)]}
                                aria-expanded={if is_picking.get() { "true" } else { "false" }} data-flx="messaging.forward-modal.button--2">
                                <SmileyIcon className={modal_styles::emojiIcon} weight="fill" data-flx="messaging.forward-modal.smiley-icon--2" />
                            </button>
                        </FocusRing>
                    </Popout>
                </div>
            </div>
        </FocusRing>
    }
}

/// As the server counts.
fn length_of(text: &str) -> i32 {
    text.encode_utf16().count() as i32
}

#[component]
fn ForwardModal(asked: MessageForward) -> Node {
    let message: Rc<Message> = asked.message.clone();
    let selection = selection_of(&asked);
    let ForwardDestinations { composer_channel, options, filter_text, selected, selected_options } = use_forward_destinations(&message, &selection);
    let comment = use_state(Str::default);
    let is_forwarding = use_state(|| false);
    let search_input = use_ref(|| None::<HtmlElement>);
    let is_unfiltered = filter_text.with(|text| text.is_empty());
    use_effect(is_unfiltered, move || {
        if let Some(input) = search_input.get().filter(|_| is_unfiltered) {
            let _ = input.focus();
        }
    });
    let chosen = selected.get();
    let is_comment_disabled = selected_options.iter().any(|option| option.slowmode_enabled);
    let is_blocked = selected_options.iter().any(|option| option.slowmode_remaining > 0.0);
    let is_too_long = !is_comment_disabled && length_of(&comment.get()) > get_max_message_length() as i32;
    let send = use_latest(with!((asked, chosen) move |skip_navigation: bool| {
        if chosen.is_empty() || block_if_account_limited() || is_forwarding.get() || is_blocked {
            return;
        }
        if is_too_long {
            show_too_long();
            return;
        }
        is_forwarding.set(true);
        let words = Some(Str::from(comment.get().trim().to_owned())).filter(|words| !is_comment_disabled && !words.is_empty());
        let (asked, chosen) = (asked.clone(), chosen.clone());
        view::spawn(async move {
            forward(asked, chosen, words, skip_navigation).await;
            is_forwarding.set(false);
        });
    }));
    let toggle = use_callback((), move |destination| ForwardDestinations::toggle(filter_text, selected, destination));
    let submit = with!((send) move |()| send.call(false));
    let is_full = chosen.len() >= MAX_FORWARD_DESTINATIONS;
    let rows = options.into_iter().map(|option| {
        let destination = option.destination;
        jsx! { <DestinationRow key={format!("{destination:?}")} option={option} isSelected={chosen.contains(&destination)} isFull={is_full} onToggle={&toggle} /> }
    });
    let rows: Vec<Node> = rows.collect();
    let list = if rows.is_empty() {
        jsx! { <div className={selector_styles::emptyState} data-flx="messaging.forward-modal.div--3"><Trans>{tr!("No channels found")}</Trans></div> }
    } else {
        jsx! { <div className={selector_styles::itemList} data-flx="messaging.forward-modal.div--4">{rows}</div> }
    };
    let search_icon = jsx! {
        <MagnifyingGlassIcon className={selector_styles::searchIcon} weight="bold" data-flx="messaging.forward-modal.magnifying-glass-icon" />
    };
    jsx! {
        <modal::Root size={ModalSize::Small} centered={true} className={selector_styles::selectorRoot} initialFocusRef={ElementRef::from(search_input)}
            data-flx="messaging.forward-modal.modal-root">
            <modal::Header title={tr!("Forward message")} data-flx="messaging.forward-modal.modal-header">
                <div className={selector_styles::headerSearch} data-flx="messaging.forward-modal.div">
                    <Input ref={search_input} type="text" value={filter_text.get()} onChange={move |e: AnyEvent| filter_text.set(e.value().into())}
                        placeholder={tr!("Search")} aria-label={tr!("Search")} maxLength={100} leftIcon={search_icon}
                        className={selector_styles::headerSearchInput} data-flx="messaging.forward-modal.input.set-search-query.text" />
                </div>
            </modal::Header>
            <modal::Content noPadding={true} className={selector_styles::selectorContent} data-flx="messaging.forward-modal.modal-content">
                <div className={selector_styles::listContainer} data-flx="messaging.forward-modal.div--2">
                    <Scroller className={selector_styles::scroller} key="forward-modal-channel-list-scroller" fade={false} data-flx="messaging.forward-modal.scroller">
                        {list}
                    </Scroller>
                </div>
            </modal::Content>
            <div className={modal_styles::footerSection} data-flx="messaging.forward-modal.div--8">
                <RelayForwardNotice message={&message} selected={chosen.clone()} />
                <RelayForwardProgress message={&message} files={selection.attachment_ids.clone()} active={is_forwarding.get()} />
                <ForwardMessagePreview message={&message} selection={selection} embedChannel={composer_channel.clone()} />
                <Comment channel={composer_channel} messageChannel={message.channel_id} text={comment} disabled={is_comment_disabled}
                    notice={resolve_notice(&selected_options)} onSubmit={submit} />
            </div>
            <modal::Footer data-flx="messaging.forward-modal.modal-footer">
                <Button variant={ButtonVariant::Secondary} onClick={|| modal_commands::pop()} data-flx="messaging.forward-modal.button.pop">
                    <Trans>{tr!("Cancel")}</Trans>
                </Button>
                <Button onClick={move |event: MouseEvent| send.call(event.shift_key())}
                    disabled={chosen.is_empty() || is_forwarding.get() || is_blocked || is_too_long}
                    submitting={is_forwarding.get()} data-flx="messaging.forward-modal.button.forward">
                    {tr!("Send ({selectedCount}/{selectionLimit})", selectedCount = chosen.len(), selectionLimit = MAX_FORWARD_DESTINATIONS)}
                </Button>
            </modal::Footer>
        </modal::Root>
    }
}
