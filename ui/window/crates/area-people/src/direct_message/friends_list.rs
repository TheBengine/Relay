// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/friends/views/FriendsList.tsx and PendingFriendsView.tsx

use super::empty_state_view::EmptyStateView;
use super::friend_list_item::FriendListItem;
use super::friends_list_section::ListSection;
use base::constants::user_constants::relationship_types;
use base::{tr, Id};
use css::{FriendsList as list_styles, PendingFriendsView as pending_styles};
use state::presence::presence::is_offline_status;
use state::user::nickname_utils::{get_nickname, NameScope};
use state::{presence, relationships, users};
use ui::Scroller;
use view::prelude::*;

fn ids_of(kind: u32) -> Vec<Id> {
    relationships().get_relationships().iter().filter(|with| with.kind == kind).map(|with| with.id).collect()
}

fn name_of(id: Id) -> Option<Str> {
    users().get_user(id).map(|user| get_nickname(&user, NameScope::NoGuild, None))
}

/// Whom the search finds, by name. `query` is in small letters.
fn found(ids: Vec<Id>, query: &str) -> Vec<Id> {
    let matches = |id: &Id| {
        let user = users().get_user(*id);
        let username = user.as_ref().map(|user| user.username.clone()).unwrap_or_default();
        query.is_empty() || format!("{} {username}", name_of(*id).unwrap_or_default()).to_lowercase().contains(query)
    };
    let mut named: Vec<_> = ids.into_iter().filter(matches).map(|id| (id, name_of(id).unwrap_or_default())).collect();
    named.sort_by(|(_, a), (_, b)| base::time::compare(a, b, "", "{}"));
    named.into_iter().map(|(id, _)| id).collect()
}

fn rows(ids: Vec<Id>, kind: u32) -> Vec<Node> {
    ids.into_iter().map(|id| jsx! { <FriendListItem key={id.to_string()} userId={id} relationshipType={kind} /> }).collect()
}

#[component]
pub fn FriendsList(show_online_only: bool, search_query: Str, on_add: Callback) -> Node {
    let query = search_query.trim().to_lowercase();
    let friends = ids_of(relationship_types::FRIEND);
    if friends.is_empty() {
        return jsx! { <EmptyStateView title={tr!("No friends yet")} subtitle={tr!("Add a friend by their username to write to each other and call.")} onAdd={on_add} /> };
    }
    let tab: Vec<Id> = friends.into_iter().filter(|id| !show_online_only || !is_offline_status(&presence().get_status(*id))).collect();
    if show_online_only && tab.is_empty() && query.is_empty() {
        return jsx! {
            <EmptyStateView title={tr!("None of your friends are online")} subtitle={tr!("When they come online, they'll appear right here.")} />
        };
    }
    let visible = found(tab, &query);
    if !query.is_empty() && visible.is_empty() {
        return jsx! { <EmptyStateView title={tr!("No friends match that search")} subtitle={tr!("Try another name or check your spelling.")} /> };
    }
    jsx! {
        <Scroller key="friends-list-view-scroller" className={list_styles::scroller} data-flx="channel.friends.views.friends-list.scroller">
            <div className={list_styles::friendsListContainer} data-flx="channel.friends.views.friends-list.friends-list-container">
                <ListSection title={if show_online_only { tr!("Online") } else { tr!("All friends") }} count={visible.len()}>
                    {rows(visible, relationship_types::FRIEND)}
                </ListSection>
            </div>
        </Scroller>
    }
}

#[component]
pub fn PendingFriendsView(search_query: Str) -> Node {
    let query = search_query.trim().to_lowercase();
    let incoming = ids_of(relationship_types::INCOMING_REQUEST);
    let outgoing = ids_of(relationship_types::OUTGOING_REQUEST);
    if incoming.is_empty() && outgoing.is_empty() {
        return jsx! { <EmptyStateView title={tr!("No pending requests")} subtitle={tr!("Pending friend requests show up here.")} /> };
    }
    let (incoming, outgoing) = (found(incoming, &query), found(outgoing, &query));
    if incoming.is_empty() && outgoing.is_empty() {
        return jsx! { <EmptyStateView title={tr!("No pending requests match that search")} subtitle={tr!("Try a different name.")} /> };
    }
    jsx! {
        <Scroller key="pending-friends-view-scroller" className={pending_styles::scroller} data-flx="channel.friends.views.pending-friends-view.scroller">
            <div className={pending_styles::pendingViewContainer} data-flx="channel.friends.views.pending-friends-view.pending-view-container">
                {(!incoming.is_empty()).then(|| jsx! {
                    <ListSection title={tr!("Incoming friend requests")} count={incoming.len()} marginBottom={true}>
                        {rows(incoming, relationship_types::INCOMING_REQUEST)}
                    </ListSection>
                })}
                {(!outgoing.is_empty()).then(|| jsx! {
                    <ListSection title={tr!("Outgoing friend requests")} count={outgoing.len()}>
                        {rows(outgoing, relationship_types::OUTGOING_REQUEST)}
                    </ListSection>
                })}
            </div>
        </Scroller>
    }
}
