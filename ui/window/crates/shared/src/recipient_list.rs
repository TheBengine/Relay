// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/shared/RecipientList.tsx

//! People and groups to send something to, each with a button.

use crate::avatars::StatusAwareAvatar;
use crate::controls::group_dm_avatar;
use base::constants::channel_constants::channel_types;
use base::constants::user_constants::relationship_types;
use base::{texts, tr, Id};
use css::RecipientList as styles;
use host::http::Error;
use icons::{MagnifyingGlassIcon, Weight};
use state::channel::channel_utils::get_dm_display_name;
use state::channel::private_channel_commands::ensure_dm_channel;
use state::messaging::dm_action_error::show_dm_action_error_modal;
use state::messaging::message_commands::{self, SendMessageParams};
use state::user::account_limit_utils::block_if_account_limited;
use state::user::nickname_utils::{format_name_for_streamer_mode, get_nickname};
use state::{channels, relationships, users, User};
use std::collections::BTreeSet;
use std::rc::Rc;
use ui::components::form::Input;
use ui::{Button, ButtonVariant, Trans};
use ui_base::scroller::Scroller;
use view::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecipientKind {
    Dm,
    GroupDm,
    Friend,
}

#[derive(Clone, PartialEq)]
pub struct RecipientItem {
    /// Of the group, or of the person.
    pub id: Id,
    pub user: Rc<User>,
    pub kind: RecipientKind,
    pub channel_id: Option<Id>,
    pub channel_name: Option<Str>,
}

fn find_recipients() -> Vec<RecipientItem> {
    let friends = relationships().get_relationships();
    let mut friends: Vec<Id> = friends.iter().filter(|one| one.kind == relationship_types::FRIEND).map(|one| one.id).collect();
    let conversations = channels().dm_channels();
    let first = |ids: &[Id]| ids.first().and_then(|id| users().get_user(*id));
    let mut recipients = Vec::new();
    for channel in conversations.iter().filter(|channel| channel.kind == channel_types::DM) {
        let Some(user) = first(&channel.recipient_ids) else { continue };
        let Some(at) = friends.iter().position(|id| *id == user.id) else { continue };
        friends.remove(at);
        let (channel_id, channel_name) = (Some(channel.id), channel.name.clone());
        recipients.push(RecipientItem { id: user.id, user, kind: RecipientKind::Dm, channel_id, channel_name });
    }
    for channel in conversations.iter().filter(|channel| channel.kind == channel_types::GROUP_DM) {
        let Some(user) = first(&channel.recipient_ids) else { continue };
        let (channel_id, channel_name) = (Some(channel.id), Some(get_dm_display_name(channel)));
        recipients.push(RecipientItem { id: channel.id, user, kind: RecipientKind::GroupDm, channel_id, channel_name });
    }
    recipients.extend(friends.into_iter().filter_map(|id| {
        let user = users().get_user(id)?;
        Some(RecipientItem { id, user, kind: RecipientKind::Friend, channel_id: None, channel_name: None })
    }));
    recipients
}

/// Those who can be sent something. They stay in the order they had at first; who comes later stands behind them.
pub fn use_recipient_items() -> Vec<RecipientItem> {
    let first_order = use_ref(|| None::<Vec<Id>>);
    let mut recipients = find_recipients();
    match first_order.get() {
        None => first_order.set(Some(recipients.iter().map(|one| one.id).collect())),
        Some(order) => recipients.sort_by_key(|one| order.iter().position(|id| *id == one.id).unwrap_or(usize::MAX)),
    }
    recipients
}

fn is_match(item: &RecipientItem, query: &str) -> bool {
    let holds = |text: &str| text.to_lowercase().contains(query);
    holds(&item.user.username) || holds(&get_nickname(&item.user, None, None)) || item.channel_name.as_deref().is_some_and(holds)
}

#[component]
pub fn RecipientList(
    recipients: Vec<RecipientItem>,
    sending_to: Rc<BTreeSet<Id>>,
    sent_to: Rc<BTreeSet<Id>>,
    on_send: Callback<RecipientItem>,
    default_button_label: Node,
    /// "Sent"
    sent_button_label: Node,
    button_class_name: Option<Str>,
    search_placeholder: Option<Str>,
    #[default("recipient-list-scroller")] scroller_key: Str,
    search_query: Option<Str>,
    on_search_query_change: Option<Callback<Str>>,
    #[default(true)] show_search_input: bool,
    empty_text: Node,
) -> Node {
    let list_id = use_id();
    let internal_query = use_state(Str::default);
    let search_query = search_query.unwrap_or_else(|| internal_query.get());
    let is_searching = !search_query.trim().is_empty();
    let query = search_query.to_lowercase();
    let shown: Vec<_> = recipients.into_iter().filter(|item| !is_searching || is_match(item, &query)).collect();
    let search = move |event: AnyEvent| {
        let value = Str::from(event.value());
        match &on_search_query_change {
            Some(change) => change.call(value),
            None => internal_query.set(value),
        }
    };
    let search_icon = jsx! {
        <MagnifyingGlassIcon size={20} weight={Weight::Bold} className={styles::searchIcon} data-flx="app.recipient-list.search-icon" />
    };
    let row = |item: RecipientItem| {
        let id = item.id;
        let is_sent = sent_to.contains(&id);
        let (name, secondary) = match item.kind {
            RecipientKind::GroupDm => (item.channel_name.clone().unwrap_or_default(), Str::from(texts::GROUP_DM)),
            RecipientKind::Dm => (get_nickname(&item.user, None, None), Str::from(texts::DIRECT_MESSAGE)),
            RecipientKind::Friend => (get_nickname(&item.user, None, None), format_name_for_streamer_mode(&item.user.username)),
        };
        let group = item.channel_id.filter(|_| item.kind == RecipientKind::GroupDm).and_then(|id| channels().get_channel(id));
        let part = |name: &str| format!("{list_id}-{id}-{name}");
        let send = with!((on_send, item) move || on_send.call(item.clone()));
        let label = match (is_sent, sent_button_label.is_empty()) {
            (true, true) => Str::from(texts::SENT).into_node(),
            (true, false) => sent_button_label.clone(),
            (false, _) => default_button_label.clone(),
        };
        jsx! {
            <div key={id.0} className={styles::friendItem} data-flx="app.recipient-list.friend-item">
                <div className={styles::friendItemLeft} data-flx="app.recipient-list.friend-item-left">
                    {match &group {
                        Some(channel) => group_dm_avatar(channel, 32),
                        None => jsx! { <StatusAwareAvatar user={item.user.clone()} size={32} data-flx="app.recipient-list.status-aware-avatar" /> },
                    }}
                    <div className={styles::friendInfo} data-flx="app.recipient-list.friend-info">
                        <span id={part("name")} className={styles::friendName} data-flx="app.recipient-list.friend-name">{name}</span>
                        <span id={part("secondary")} className={styles::friendSecondary} data-flx="app.recipient-list.friend-secondary">{secondary}</span>
                    </div>
                </div>
                <Button id={part("action")} aria-labelledby={format!("{} {}", part("action"), part("name"))} aria-describedby={part("secondary")} small
                    variant={ButtonVariant::Secondary} onClick={send} disabled={is_sent} submitting={sending_to.contains(&id)}
                    className={button_class_name.clone().unwrap_or(styles::actionButton.into())} data-flx="app.recipient-list.action-button.send">
                    {label}
                </Button>
            </div>
        }
    };
    jsx! {
        <div className={styles::content} data-flx="app.recipient-list.content">
            {show_search_input.then(|| jsx! {
                <Input value={search_query.clone()} onChange={search} placeholder={search_placeholder.unwrap_or(texts::SEARCH_FRIENDS.into())}
                    leftIcon={search_icon} className={styles::searchInput} data-flx="app.recipient-list.search-input.search-change" />
            })}
            <div className={styles::listContainer} data-flx="app.recipient-list.list-container">
                <Scroller className={styles::scroller} key={scroller_key} fade={false} data-flx="app.recipient-list.scroller">
                    {if shown.is_empty() {
                        jsx! {
                            <div className={styles::noResults} data-flx="app.recipient-list.no-results">
                                {if is_searching {
                                    jsx! { <Trans>{tr!("No friends match that.")}</Trans> }
                                } else if empty_text.is_empty() {
                                    jsx! { <Trans>{tr!("No friends or direct messages yet.")}</Trans> }
                                } else {
                                    empty_text
                                }}
                            </div>
                        }
                    } else {
                        jsx! {
                            <div className={styles::friendList} data-flx="app.recipient-list.friend-list">
                                {shown.into_iter().map(row).collect::<Vec<_>>()}
                            </div>
                        }
                    }}
                </Scroller>
            </div>
        </div>
    }
}

#[derive(Clone)]
pub struct LinkSending {
    pub sending_to: Rc<BTreeSet<Id>>,
    pub sent_to: Rc<BTreeSet<Id>>,
    pub send: Callback<RecipientItem>,
}

/// Sends a text to those chosen, in the conversation with them. `None` from `get_content`: not ready yet.
pub fn use_send_link_to_recipients(get_content: impl Fn() -> Option<Str> + 'static, on_error: Option<Callback<Rc<Error>>>) -> LinkSending {
    let sending_to = use_state(Rc::<BTreeSet<Id>>::default);
    let sent_to = use_state(Rc::<BTreeSet<Id>>::default);
    let change = |ids: State<Rc<BTreeSet<Id>>>, id: Id, there: bool| {
        ids.update(move |ids| {
            let ids = Rc::make_mut(ids);
            if there { ids.insert(id) } else { ids.remove(&id) };
        });
    };
    let send = move |item: RecipientItem| {
        let Some(content) = get_content() else { return };
        if block_if_account_limited() {
            return;
        }
        let on_error = on_error.clone();
        change(sending_to, item.id, true);
        view::spawn(async move {
            let channel = match item.channel_id {
                Some(channel) => Ok(channel),
                None => ensure_dm_channel(item.user.id).await,
            };
            match channel {
                Ok(channel) => {
                    let params = SendMessageParams { content, nonce: Id::at(base::time::now()), ..Default::default() };
                    if message_commands::send(channel, params).wait().await.is_some() {
                        change(sent_to, item.id, true);
                    }
                }
                Err(error) => match on_error {
                    Some(on_error) => on_error.call(Rc::new(error)),
                    None => show_dm_action_error_modal(&error),
                },
            }
            change(sending_to, item.id, false);
        });
    };
    LinkSending { sending_to: sending_to.get(), sent_to: sent_to.get(), send: Callback::new(send) }
}
