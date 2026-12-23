// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/modals/MessageReactionsModal.tsx and hooks/useMessageReactionsState.ts

use super::counted_set_users_page::use_counted_set_users_page;
use super::message_reactions_content::{MessageReactionsFilters, MessageReactionsReactorsList};
use super::reaction_utils::get_reaction_key;
use base::wire::{Reaction, ReactionEmoji};
use base::{tr, Id, Permissions};
use css::MessageReactionsModal as styles;
use icons::TrashIcon;
use state::messaging::counted_set_users_fetch::CountedSetUsersFetchOptions;
use state::messaging::reaction_commands::{get_reactions, load_more_reactions, remove_reaction, remove_reaction_emoji};
use state::messaging::reaction_utils::emoji_equals;
use state::permissions::permission::On;
use state::slots::{self, EmojiMenu};
use state::{channels, message_reactions, messaging_messages, permission, users, User};
use std::rc::Rc;
use ui::action_menu::menu_group::MenuGroup;
use ui::action_menu::menu_item::MenuItem;
use ui::commands::{context_menu_commands, modal_commands};
use ui::dialogs::modal;
use ui::Trans;
use ui_base::scroller::ScrollOverflow;
use view::prelude::*;

const FIRST_PAGE: u32 = 100;

/// `handleReactionContextMenu`: an emoji's own menu, and taking the reaction off the message.
fn open_reaction_menu(channel_id: Id, message_id: Id, emoji: ReactionEmoji, can_manage: bool, event: MouseEvent) {
    let custom = emoji.id.value().copied();
    if custom.is_none() && !can_manage {
        return;
    }
    event.prevent_default();
    event.stop_propagation();
    let (name, animated) = (emoji.name.clone(), emoji.animated.value() == Some(&true));
    let remove_all = Callback::new(move |on_close: Callback| {
        let remove = with!((emoji) move || {
            remove_reaction_emoji(channel_id, message_id, &emoji);
            on_close.call(());
        });
        jsx! {
            <MenuGroup data-flx="messaging.message-reactions-modal.handle-reaction-context-menu.menu-group">
                <MenuItem icon={jsx! { <TrashIcon data-flx="messaging.message-reactions-modal.handle-reaction-context-menu.trash-icon" /> }}
                    onClick={remove} danger={true}
                    data-flx="messaging.message-reactions-modal.handle-reaction-context-menu.menu-item.remove-reaction-emoji">
                    {tr!("Remove reaction")}
                </MenuItem>
            </MenuGroup>
        }
    });
    match custom {
        Some(id) => slots::EMOJI_MENU.call(EmojiMenu {
            emoji: id.to_string().into(),
            name,
            animated,
            guild: None,
            channel: None,
            message: None,
            event,
            extra: can_manage.then_some(remove_all),
        }),
        None => context_menu_commands::open_from_event(&event, move |on_close: Callback| remove_all.call(on_close), Default::default()),
    }
}

#[component]
pub fn MessageReactionsModal(channel_id: Id, message_id: Id, open_to_reaction: Reaction) -> Node {
    let selected = use_state(|| open_to_reaction);
    let has_message = messaging_messages().get_message(channel_id, message_id).is_some();
    let reactions = message_reactions().get_message_reactions(message_id);
    let guild_id = channels().get_channel(channel_id).and_then(|channel| channel.guild_id);
    let can_manage = permission().can(Permissions::MANAGE_MESSAGES, On::Channel(channel_id));
    let chosen = selected.get();
    let current = reactions.iter().find(|reaction| emoji_equals(&reaction.emoji, &chosen.emoji)).cloned();
    use_effect((has_message, reactions.clone(), chosen.clone()), with!((reactions, current) move || match reactions.first() {
        Some(first) if has_message => {
            if current.is_none() {
                selected.set(first.clone());
            }
        }
        _ => modal_commands::pop(),
    }));
    let count = current.as_ref().map_or(0, |reaction| reaction.count);
    let total = Some(current.as_ref().map_or(chosen.count, |reaction| reaction.count));
    let page = use_counted_set_users_page(
        message_reactions(),
        message_id,
        has_message.then(|| chosen.emoji.clone()),
        count,
        FIRST_PAGE,
        move |emoji| {
            view::spawn(async move {
                let options = CountedSetUsersFetchOptions { limit: Some(FIRST_PAGE), after: None, total_count: total };
                // The store remembers that it failed.
                let _ = get_reactions(channel_id, message_id, &emoji, options).await;
            });
        },
        move |emoji| view::spawn(async move { load_more_reactions(channel_id, message_id, &emoji, total).await }),
    );
    if !has_message {
        return Node::Empty;
    }
    let current_user_id = users().current_user_id();
    let emoji = chosen.emoji.clone();
    let remove = Callback::new(with!((emoji) move |reactor: Rc<User>| {
        let whose = Some(reactor.id).filter(|id| current_user_id != Some(*id));
        remove_reaction(channel_id, message_id, &emoji, whose);
    }));
    let menu = move |(reaction, event): (Reaction, MouseEvent)| open_reaction_menu(channel_id, message_id, reaction.emoji, can_manage, event);
    jsx! {
        <modal::Root className={styles::modalRoot} data-flx="messaging.message-reactions-modal.modal-root">
            <modal::Header title={jsx! { <Trans>{tr!("Reactions")}</Trans> }} data-flx="messaging.message-reactions-modal.modal-header" />
            <modal::Content className={styles::modalContent} noPadding={true} overflow={ScrollOverflow::Hidden} showTrack={false}
                data-flx="messaging.message-reactions-modal.modal-content">
                <div className={styles::modalLayout} data-flx="messaging.message-reactions-modal.modal-layout">
                    <div className={styles::sidebar} data-flx="messaging.message-reactions-modal.sidebar">
                        <div className={styles::reactionFiltersPane} data-flx="messaging.message-reactions-modal.reaction-filters-pane">
                            <MessageReactionsFilters messageId={message_id} reactions={reactions} selectedReaction={chosen}
                                onSelectReaction={move |reaction| selected.set(reaction)} onReactionContextMenu={menu} />
                        </div>
                    </div>
                    <div className={styles::reactionListContainer} data-flx="messaging.message-reactions-modal.reaction-list-container">
                        <MessageReactionsReactorsList channelId={channel_id} reactors={page.users} isLoading={page.is_loading} hasMore={page.has_more}
                            onLoadMore={page.load_more} canManageMessages={can_manage} currentUserId={current_user_id} guildId={guild_id}
                            scrollerKey={format!("message-reactions-reactor-scroller-{}", get_reaction_key(message_id, &emoji))}
                            loadingLabel={tr!("Loading reactions")} onRemoveReactor={remove} />
                    </div>
                </div>
            </modal::Content>
        </modal::Root>
    }
}
