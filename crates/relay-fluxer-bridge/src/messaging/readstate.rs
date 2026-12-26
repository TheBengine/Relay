//! Read state: Relay counts by message sequence, Fluxer by the id of the
//! last message read.
use super::message::{self, Lookup};
use crate::world::{iso_from_ms, Scope};
use crate::Ids;
use relay_protocol::{Message, ReadState};
use serde_json::{json, Value};

/// The last message read, among the messages the bridge holds for that
/// conversation: the one with the highest sequence at or below Relay's mark,
/// or the person's own messages right after it. Relay's mark stays where it was
/// when somebody writes, and nobody's own message is new to them.
pub fn last_read<'a>(
    state: &ReadState,
    own_user_id: &str,
    known: impl IntoIterator<Item = &'a Message>,
) -> Option<&'a Message> {
    let mut known: Vec<_> = known.into_iter().filter(|m| m.sequence > 0).collect();
    known.sort_by_key(|m| m.sequence);
    let after = known.partition_point(|m| m.sequence <= state.last_read_sequence);
    let read = known[..after].last().copied();
    // Somebody else's unread message can be missing here, before the first known one.
    if read.is_none() && state.unread_count > 0 {
        return None;
    }
    let own = known[after..].iter().take_while(|m| m.author.id == own_user_id);
    own.last().copied().or(read)
}

/// Older than every message. It stands for a conversation with unread messages
/// of which no read one is known here. Without a read mark the client goes by
/// the age of the channel's id, which is new on this PC: it takes everything
/// written before as read, and never sends a mark for it.
const BEFORE_EVERYTHING: &str = "1";

/// The id of the last message read, for the client. `None` when nothing is
/// unread and no message is known.
pub fn read_mark(
    scope: &Scope,
    ids: &mut dyn Ids,
    state: &ReadState,
    read: Option<&Message>,
    newest: Option<&Message>,
) -> Option<String> {
    if state.unread_count > 0 && read.is_none() {
        return Some(BEFORE_EVERYTHING.into());
    }
    read.or(newest).map(|m| message::snowflake(scope, ids, m))
}

/// One entry of READY's `read_states` (Fluxer's `ReadStateResponse`).
///
/// `read` is the last message read when the bridge holds it. When it does
/// not and nothing is unread, the newest message stands in for it, so the
/// channel does not show as unread. See `read_mark`. `pins_seen_ms` is from `local::Local`.
pub fn read_state_json(
    scope: &Scope,
    ids: &mut dyn Ids,
    lookup: &dyn Lookup,
    state: &ReadState,
    read: Option<&Message>,
    newest: Option<&Message>,
    pins_seen_ms: Option<u64>,
) -> Option<Value> {
    let channel = message::fluxer_channel(
        scope,
        ids,
        lookup,
        state.channel_id.as_deref(),
        state.peer_id.as_deref(),
    )?;
    let last_message_id = read_mark(scope, ids, state, read, newest);
    Some(json!({
        "id": channel,
        "mention_count": state.mention_count,
        "last_message_id": last_message_id,
        "last_pin_timestamp": pins_seen_ms.map(iso_from_ms),
        "version": state.last_read_sequence.to_string(),
    }))
}

/// The sequence to send in `Command::MarkRead` for a Fluxer ack, or `None`
/// when Relay's mark is already there or later (marks never move back).
pub fn mark_sequence(state: Option<&ReadState>, acked: &Message) -> Option<u64> {
    if acked.sequence == 0 {
        return None;
    }
    match state {
        Some(state) if state.last_read_sequence >= acked.sequence => None,
        _ => Some(acked.sequence),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::IdMap;
    use crate::messaging::message::tests::person;

    struct NoGroups;
    impl Lookup for NoGroups {
        fn member(&self, _: &str) -> Option<relay_protocol::User> {
            None
        }
        fn channel_by_name(&self, _: &str) -> Option<String> {
            None
        }
        fn is_group(&self, channel: &str) -> bool {
            channel == "g-friends"
        }
        fn media_origin(&self) -> &str {
            ""
        }
    }

    const SCOPE: Scope = Scope {
        server_id: "srv",
        own_user_id: "u-me",
        now_ms: 1_800_000_000_000,
    };

    fn msg(id: &str, sequence: u64) -> Message {
        Message {
            id: id.into(),
            channel_id: Some("c".into()),
            recipient_id: None,
            author: person("u-bob", "bob"),
            content: String::new(),
            created_at: "2026-12-11T10:00:00Z".into(),
            edited_at: None,
            attachments: vec![],
            reactions: vec![],
            sequence,
            reply_to_id: None,
            mentions: vec![],
            client_id: None,
            pinned_at: None,
        }
    }

    fn state(channel: Option<&str>, peer: Option<&str>, read: u64, unread: u64) -> ReadState {
        ReadState {
            channel_id: channel.map(Into::into),
            peer_id: peer.map(Into::into),
            last_read_sequence: read,
            unread_count: unread,
            mention_count: 2,
        }
    }

    #[test]
    fn last_read_is_the_highest_sequence_at_the_mark() {
        let known = [msg("a", 1), msg("b", 3), msg("c", 5), msg("x", 0)];
        assert_eq!(
            last_read(&state(Some("c"), None, 4, 1), "u-me", &known).unwrap().id,
            "b"
        );
        assert_eq!(
            last_read(&state(Some("c"), None, 5, 0), "u-me", &known).unwrap().id,
            "c"
        );
        assert!(last_read(&state(Some("c"), None, 0, 3), "u-me", &known).is_none());
    }

    #[test]
    fn own_messages_after_the_mark_are_read() {
        let mine = |id: &str, sequence| Message { author: person("u-me", "me"), ..msg(id, sequence) };
        let last = |read, unread, known: &[Message]| {
            last_read(&state(Some("c"), None, read, unread), "u-me", known).map(|m| m.id.clone())
        };
        assert_eq!(last(1, 0, &[msg("a", 1), mine("b", 2), mine("c", 3)]).as_deref(), Some("c"));
        // Only up to somebody else's unread message.
        assert_eq!(last(1, 1, &[msg("a", 1), mine("b", 2), msg("c", 3), mine("d", 4)]).as_deref(), Some("b"));
        assert_eq!(last(1, 1, &[msg("a", 1), msg("b", 2), mine("c", 3)]).as_deref(), Some("a"));
        // The first message of a channel, and one after messages not known here.
        assert_eq!(last(0, 0, &[mine("a", 1)]).as_deref(), Some("a"));
        assert_eq!(last(1, 2, &[mine("d", 4)]), None);
    }

    #[test]
    fn read_states_name_fluxer_channels_and_messages() {
        let dir = tempfile::tempdir().unwrap();
        let mut ids = IdMap::open(dir.path()).unwrap();
        let newest = msg("n", 9);
        let read = msg("r", 4);
        let all_read = state(Some("c"), None, 9, 0);
        let entry = read_state_json(
            &SCOPE,
            &mut ids,
            &NoGroups,
            &all_read,
            None,
            Some(&newest),
            Some(0),
        )
        .unwrap();
        assert_eq!(entry["id"], SCOPE.channel_id(&mut ids, "c"));
        assert_eq!(
            entry["last_message_id"],
            message::snowflake(&SCOPE, &mut ids, &newest)
        );
        assert_eq!(entry["mention_count"], 2);
        assert_eq!(entry["version"], "9");
        assert_eq!(entry["last_pin_timestamp"], iso_from_ms(0));

        let unread = state(None, Some("u-bob"), 4, 5);
        let entry = read_state_json(
            &SCOPE,
            &mut ids,
            &NoGroups,
            &unread,
            None,
            Some(&newest),
            None,
        )
        .unwrap();
        assert_eq!(entry["last_message_id"], "1");
        assert_eq!(entry["last_pin_timestamp"], Value::Null);
        let entry = read_state_json(
            &SCOPE,
            &mut ids,
            &NoGroups,
            &unread,
            Some(&read),
            Some(&newest),
            None,
        )
        .unwrap();
        assert_eq!(
            entry["last_message_id"],
            message::snowflake(&SCOPE, &mut ids, &read)
        );
        assert_eq!(
            entry["id"],
            Ids::snowflake(&mut ids, crate::ids::Kind::DmChannel, "srv/u-bob", 0)
        );
        let group = state(Some("g-friends"), None, 0, 0);
        let entry = read_state_json(&SCOPE, &mut ids, &NoGroups, &group, None, None, None).unwrap();
        assert_eq!(entry["last_message_id"], Value::Null);
        assert_eq!(
            entry["id"],
            Ids::snowflake(&mut ids, crate::ids::Kind::GroupDm, "g-friends", 0)
        );
        assert!(read_state_json(
            &SCOPE,
            &mut ids,
            &NoGroups,
            &state(None, None, 0, 0),
            None,
            None,
            None
        )
        .is_none());
    }

    #[test]
    fn marks_never_move_back() {
        let at = state(Some("c"), None, 5, 0);
        assert_eq!(mark_sequence(Some(&at), &msg("a", 4)), None);
        assert_eq!(mark_sequence(Some(&at), &msg("a", 5)), None);
        assert_eq!(mark_sequence(Some(&at), &msg("a", 6)), Some(6));
        assert_eq!(mark_sequence(None, &msg("a", 2)), Some(2));
        assert_eq!(mark_sequence(None, &msg("a", 0)), None);
    }
}
