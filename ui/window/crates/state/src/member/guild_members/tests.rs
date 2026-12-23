// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;
use base::wire::Field;

fn member(id: u64, roles: &[u64]) -> wire::Member {
    wire::Member {
        user: Field::Is(wire::User { id: Id(id), username: Field::Is(format!("u{id}").into()), ..Default::default() }),
        roles: Field::Is(roles.iter().map(|role| Id(*role)).collect()),
        joined_at: Field::Is(wire::When::from_ms(1.0)),
        ..Default::default()
    }
}
fn guild(id: u64, members: Vec<wire::Member>) -> GuildReady {
    GuildReady { id: Id(id), members: Field::Is(members), ..Default::default() }
}

#[test]
fn restored_members_stay_until_the_server_denies_them() {
    let store = guild_members();
    store.handle_gateway_ready(&[guild(1, vec![member(10, &[]), member(11, &[5])])], false);
    store.handle_guild_role_delete(Id(1), Id(5));
    assert!(store.get_member(Id(1), Id(11)).unwrap().roles.is_empty());
    store.handle_gateway_ready(&[guild(1, vec![member(10, &[])])], true);
    assert_eq!(store.get_member_count(Id(1)), 2);
    assert_eq!(store.get_missing_member_ids(Id(1), &[Id(0), Id(10), Id(11), Id(12), Id(11)]), [Id(11), Id(12)]);

    let (resolve, mut answer) = promise();
    store.pending_requests.borrow_mut().insert(
        "n".into(),
        PendingMemberRequest {
            guild_id: Id(1),
            resolve,
            members: Vec::new(),
            received_chunks: 0,
            requested_user_ids: vec![Id(11), Id(12), Id(13)],
            mark_missing_as_non_members: true,
            _timeout: None,
        },
    );
    let chunk = |members, chunk_index| event::GuildMembersChunk {
        guild_id: Id(1),
        members,
        chunk_index,
        chunk_count: 2,
        not_found: Vec::new(),
        presences: Vec::new(),
        nonce: Field::Is("n".into()),
    };
    store.handle_members_chunk(&chunk(vec![member(13, &[])], 0));
    assert!(!store.is_membership_known(Id(1), Id(12)), "one chunk is still missing");
    store.handle_members_chunk(&chunk(vec![], 1));
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    let std::task::Poll::Ready(Ok(found)) = std::future::Future::poll(std::pin::Pin::new(&mut answer), &mut context) else { panic!() };
    assert_eq!(found.len(), 1);
    assert!(store.get_member(Id(1), Id(11)).is_none() && store.is_membership_known(Id(1), Id(11)));
    assert!(store.is_membership_known(Id(1), Id(12)) && store.get_missing_member_ids(Id(1), &[Id(12)]).is_empty());

    store.handle_member_remove(Id(1), Id(10));
    store.handle_member_remove(Id(1), Id(13));
    assert_eq!(store.get_member_count(Id(1)), 0);
    store.handle_member_add(Id(1), &member(10, &[]));
    assert!(store.get_member(Id(1), Id(10)).is_some());
}
