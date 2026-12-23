// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelMembers.tsx (without what the next start remembers of it)

use super::awaiting::OutlineFrame;
use super::lazy_member_list::LazyMemberList;
use super::member_list_container::MemberListContainer;
use super::member_list_group_header::MemberListGroupHeader;
use super::member_list_item::MemberListItem;
use super::member_list_unavailable_fallback::{MemberListUnavailable, MemberListUnavailableFallback};
use super::member_list_utils::{get_group_dm_member_groups, GroupDMMemberGroup};
use base::Id;
use css::ChannelMembers as styles;
use state::{presence, users, Channel, Guild};
use std::rc::Rc;
use view::prelude::*;

#[component]
fn GroupDMMemberListGroup(group: GroupDMMemberGroup, channel_id: Id, owner_id: Option<Id>) -> Node {
    let members = group.users.iter().map(|user| jsx! {
        <MemberListItem key={user.id} user={user} channelId={channel_id} status={presence().get_status(user.id)}
            isOwner={Some(user.id) == owner_id} />
    });
    jsx! {
        <div className={styles::groupContainer} data-flx="channel.channel-members.group-dm-member-list-group.group-container">
            <MemberListGroupHeader groupId={group.id} name={&group.display_name} count={group.users.len() as u32}
                className={styles::groupHeader} />
            <div className={styles::membersList} data-flx="channel.channel-members.group-dm-member-list-group.members-list">
                {members.collect::<Vec<_>>()}
            </div>
            <div className={styles::groupSpacer} data-flx="channel.channel-members.group-dm-member-list-group.group-spacer" />
        </div>
    }
}

#[component]
fn GroupDMChannelMembers(channel: Rc<Channel>) -> Node {
    let ids = users().current_user_id().into_iter().chain(channel.recipient_ids.iter().copied());
    let member_groups = get_group_dm_member_groups(ids.filter_map(|id| users().get_user(id)).collect());
    let groups = member_groups.into_iter().map(|group| jsx! {
        <GroupDMMemberListGroup key={group.id} group={&group} channelId={channel.id} ownerId={channel.owner_id} />
    });
    jsx! {
        <OutlineFrame>
            <MemberListContainer channelId={channel.id}>{groups.collect::<Vec<_>>()}</MemberListContainer>
        </OutlineFrame>
    }
}

/// The people beside a channel of a community or a group.
#[component]
pub fn ChannelMembers(guild: Option<Rc<Guild>>, channel: Rc<Channel>) -> Node {
    if channel.is_group_dm() {
        return jsx! { <GroupDMChannelMembers channel={channel} /> };
    }
    let Some(guild) = guild else { return Node::Empty };
    jsx! {
        <OutlineFrame left={false}>
            {if guild.visiting {
                jsx! { <MemberListUnavailableFallback variant={MemberListUnavailable::Visiting} /> }
            } else {
                jsx! { <LazyMemberList guild={guild} channel={channel} /> }
            }}
        </OutlineFrame>
    }
}
