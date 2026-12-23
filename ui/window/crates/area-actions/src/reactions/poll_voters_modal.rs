// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/modals/PollVotersModal.tsx, PollVoterFilters.tsx
// and hooks/usePollVotersState.ts

use super::counted_set_users_page::use_counted_set_users_page;
use super::message_reactions_content::{CountFilterItem, CountFilterList, FilterAppearance, MessageReactionsReactorsList};
use base::{tr, Str};
use css::PollVotersModal as styles;
use state::messaging::poll_commands::{get_voters, load_more_voters};
use state::{channels, message_poll_votes, messaging_messages, users, Message};
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::dialogs::modal;
use ui_base::scroller::ScrollOverflow;
use view::prelude::*;

const FIRST_PAGE: u32 = 25;

#[component]
pub fn PollVotersModal(message: Rc<Message>, open_to_answer_id: u32) -> Node {
    let (channel_id, message_id) = (message.channel_id, message.id);
    let selected = use_state(|| open_to_answer_id);
    let message = messaging_messages().get_message(channel_id, message_id).unwrap_or(message);
    let counts = message_poll_votes().get_items(message_id);
    let guild_id = channels().get_channel(channel_id).and_then(|channel| channel.guild_id);
    let count_of = |id: u32| counts.iter().find(|entry| entry.id == id).map_or(0, |entry| entry.count);
    let items: Vec<(u32, CountFilterItem)> = message.poll.iter().flat_map(|poll| &poll.answers).filter_map(|answer| {
        let id = *answer.answer_id.value()?;
        let count = count_of(id);
        let votes = tr!("{count, plural, one {# vote} other {# votes}}", count = count);
        let item = CountFilterItem {
            key: id.to_string().into(),
            count,
            aria_label: tr!("{answer}, {votes}", answer = answer.poll_media.text.clone(), votes = votes),
            label: answer.poll_media.text.clone(),
            tooltip: None,
            emoji: answer.poll_media.emoji.cloned(),
        };
        Some((id, item))
    }).collect();
    let first = items.first().map(|(id, _)| *id);
    let chosen = Some(selected.get()).filter(|id| items.iter().any(|(known, _)| known == id));
    use_effect((first, chosen), move || match first {
        None => modal_commands::pop(),
        Some(first) if chosen.is_none() => selected.set(first),
        Some(_) => {}
    });
    let count = chosen.map_or(0, count_of);
    let page = use_counted_set_users_page(
        message_poll_votes(),
        message_id,
        chosen,
        count,
        FIRST_PAGE,
        move |answer| {
            view::spawn(async move {
                // The store remembers that it failed.
                let _ = get_voters(channel_id, message_id, answer, Some(count)).await;
            });
        },
        move |answer| view::spawn(async move { load_more_voters(channel_id, message_id, answer, Some(count)).await }),
    );
    let (Some(poll), Some(answer)) = (&message.poll, chosen) else { return Node::Empty };
    let select = move |key: Str| {
        if let Ok(id) = key.parse() {
            selected.set(id);
        }
    };
    jsx! {
        <modal::Root className={styles::modalRoot} data-flx="messaging.poll-voters-modal.modal-root">
            <modal::Header title={poll.question.text.clone()} data-flx="messaging.poll-voters-modal.modal-header" />
            <modal::Content className={styles::modalContent} noPadding={true} overflow={ScrollOverflow::Hidden} showTrack={false}
                data-flx="messaging.poll-voters-modal.modal-content">
                <div className={styles::modalLayout} data-flx="messaging.poll-voters-modal.modal-layout">
                    <div className={styles::sidebar} data-flx="messaging.poll-voters-modal.sidebar">
                        <CountFilterList items={items.into_iter().map(|(_, item)| item).collect::<Vec<_>>()} selectedKey={answer.to_string()}
                            onSelect={select} appearance={FilterAppearance::Row} />
                    </div>
                    <div className={styles::listContainer} data-flx="messaging.poll-voters-modal.list-container">
                        <MessageReactionsReactorsList channelId={channel_id} reactors={page.users} isLoading={page.is_loading} hasMore={page.has_more}
                            onLoadMore={page.load_more} canManageMessages={false} currentUserId={users().current_user_id()} guildId={guild_id}
                            scrollerKey={format!("poll-voters-scroller-{message_id}-{answer}")} loadingLabel={tr!("Loading votes")}
                            emptyLabel={tr!("No votes yet")} />
                    </div>
                </div>
            </modal::Content>
        </modal::Root>
    }
}
