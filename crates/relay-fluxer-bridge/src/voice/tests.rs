use super::controller::*;
use super::*;
use crate::ids::IdMap;
use crate::Request;
use relay_protocol::{Bootstrap, PrivateCall, VoiceMember};
use serde_json::{json, Value};

const NOW_MS: u64 = 1_765_454_400_000;
const NOW: u64 = NOW_MS / 1000;

fn bootstrap() -> Bootstrap {
    serde_json::from_value(json!({
        "server_name": "Relay test",
        "server_id": "srv",
        "user": {"id": "u1", "username": "benjamin", "role": "admin"},
        "members": [
            {"id": "u1", "username": "benjamin", "role": "admin"},
            {"id": "u2", "username": "alice", "role": "member"}
        ],
        "channels": [
            {"id": "v1", "name": "Voice", "kind": "voice", "topic": ""},
            {"id": "v2", "name": "Locked", "kind": "voice", "topic": "", "can_join": false},
            {"id": "call1", "name": "Call", "kind": "voice", "topic": ""}
        ],
        "voice_members": [],
        "capabilities": ["native-rtc-v1", "private-calls-v1"],
        "social": {"server_time": NOW, "friends": ["u2"], "incoming": [], "outgoing": [], "blocked": []}
    }))
    .unwrap()
}

fn scope() -> Scope<'static> {
    Scope {
        server_id: "srv",
        own_user_id: "u1",
        now_ms: NOW_MS,
    }
}

fn map() -> (tempfile::TempDir, IdMap) {
    let dir = tempfile::tempdir().unwrap();
    let map = IdMap::open(dir.path()).unwrap();
    (dir, map)
}

fn member(user: &str, channel: &str, session_id: u64) -> VoiceMember {
    VoiceMember {
        user: relay_protocol::User {
            id: user.into(),
            username: user.into(),
            role: "member".into(),
            ..Default::default()
        },
        channel_id: channel.into(),
        session_id,
        ..Default::default()
    }
}

fn call(id: &str, caller: &str, recipient: &str, state: &str) -> PrivateCall {
    PrivateCall {
        id: id.into(),
        channel_id: "call1".into(),
        caller_id: caller.into(),
        recipient_id: recipient.into(),
        state: state.into(),
        expires_at: NOW + 60,
    }
}

// ---- voice states ----

#[test]
fn first_member_list_only_primes_then_changes_become_updates() {
    let (_dir, mut ids) = map();
    let mut boot = bootstrap();
    boot.voice_members = vec![member("u2", "v1", 7)];
    let mut tracker = states::Tracker::default();
    assert!(tracker.update(&scope(), &mut ids, &boot).is_empty());
    assert!(
        tracker.update(&scope(), &mut ids, &boot).is_empty(),
        "nothing changed"
    );

    boot.voice_members[0].muted = true;
    let out = tracker.update(&scope(), &mut ids, &boot);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].event, "VOICE_STATE_UPDATE");
    assert_eq!(out[0].data["self_mute"], true);
    assert_eq!(out[0].data["connection_id"], "relay-7");
    assert_eq!(out[0].data["guild_id"], json!(scope().guild_id(&mut ids)));
    assert_eq!(
        out[0].data["channel_id"],
        json!(scope().channel_id(&mut ids, "v1"))
    );
    assert_eq!(
        out[0].data["user_id"],
        json!(scope().user_id(&mut ids, "u2"))
    );
    assert_eq!(out[0].data["e2ee_capable"], true);

    // Calls in an Open community are not end-to-end encrypted.
    boot.protection.level = relay_protocol::ProtectionLevel::Open;
    boot.voice_members[0].muted = false;
    let out = tracker.update(&scope(), &mut ids, &boot);
    assert_eq!(out[0].data["e2ee_capable"], false);

    boot.voice_members.clear();
    let out = tracker.update(&scope(), &mut ids, &boot);
    assert_eq!(out.len(), 1);
    assert_eq!(
        out[0].data["channel_id"],
        Value::Null,
        "a member who left has no channel"
    );
    assert_eq!(out[0].data["connection_id"], "relay-7");
}

#[test]
fn two_sessions_of_one_person_are_two_voice_states() {
    let (_dir, mut ids) = map();
    let mut boot = bootstrap();
    let mut tracker = states::Tracker::default();
    tracker.update(&scope(), &mut ids, &boot);
    boot.voice_members = vec![member("u2", "v1", 1), member("u2", "v1", 2)];
    let out = tracker.update(&scope(), &mut ids, &boot);
    let connections: Vec<_> = out
        .iter()
        .map(|d| d.data["connection_id"].clone())
        .collect();
    assert_eq!(connections, [json!("relay-1"), json!("relay-2")]);
}

#[test]
fn a_private_call_is_shown_on_the_direct_conversation_without_a_guild() {
    let (_dir, mut ids) = map();
    let mut boot = bootstrap();
    boot.social.calls = vec![call("k1", "u1", "u2", "accepted")];
    boot.voice_members = vec![member("u2", "call1", 3), member("u2", "v1", 4)];
    let state = states::voice_state(&scope(), &mut ids, &boot, &boot.voice_members[0]);
    assert_eq!(state["guild_id"], Value::Null);
    assert_eq!(
        state["channel_id"],
        json!(dm_channel(&scope(), &mut ids, "u2"))
    );
    let guild = states::guild_voice_states(&scope(), &mut ids, &boot);
    assert_eq!(guild.len(), 1, "READY's guild lists only its own rooms");
    assert_eq!(guild[0]["connection_id"], "relay-4");
}

#[test]
fn connection_ids_round_trip() {
    assert_eq!(states::session_id(&states::connection_id(42)), Some(42));
    assert_eq!(states::session_id("relay-x"), None);
    assert_eq!(states::session_id("other-1"), None);
}

// ---- private calls ----

#[test]
fn calls_are_created_updated_and_deleted_on_the_direct_conversation() {
    let (_dir, mut ids) = map();
    let mut boot = bootstrap();
    let mut tracker = calls::Tracker::default();
    boot.social.calls = vec![call("k1", "u2", "u1", "ringing")];
    let out = tracker.update(&scope(), &mut ids, &boot, NOW);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].event, "CALL_CREATE");
    let dm = dm_channel(&scope(), &mut ids, "u2");
    assert_eq!(out[0].data["channel_id"], json!(dm));
    assert_eq!(
        out[0].data["ringing"],
        json!([scope().user_id(&mut ids, "u1")])
    );

    assert!(tracker.update(&scope(), &mut ids, &boot, NOW).is_empty());

    boot.social.calls[0].state = "accepted".into();
    let out = tracker.update(&scope(), &mut ids, &boot, NOW);
    assert_eq!(out[0].event, "CALL_UPDATE");
    assert_eq!(out[0].data["ringing"], json!([]));

    boot.social.calls[0].state = "ended".into();
    let out = tracker.update(&scope(), &mut ids, &boot, NOW);
    assert_eq!(out[0].event, "CALL_DELETE");
    assert_eq!(out[0].data["channel_id"], json!(dm));
}

#[test]
fn an_expired_call_is_deleted_even_if_the_server_still_lists_it() {
    let (_dir, mut ids) = map();
    let mut boot = bootstrap();
    let mut tracker = calls::Tracker::default();
    boot.social.calls = vec![call("k1", "u2", "u1", "ringing")];
    tracker.update(&scope(), &mut ids, &boot, NOW);
    let out = tracker.update(&scope(), &mut ids, &boot, NOW + 61);
    assert_eq!(out[0].event, "CALL_DELETE");
}

// ---- controller ----

#[derive(Default)]
struct Fake {
    log: Vec<String>,
    connected: bool,
    fail_voice: Option<String>,
    fail_screen: Option<String>,
}

impl CallEngine for Fake {
    type Joined = &'static str;
    type Video = &'static str;
    fn set_muted(&mut self, muted: bool) {
        self.log.push(format!("muted={muted}"));
    }
    fn set_deafened(&mut self, deafened: bool) {
        self.log.push(format!("deafened={deafened}"));
    }
    fn start_voice(&mut self, joined: &'static str) -> Result<(), String> {
        self.log.push(format!("start {joined}"));
        match self.fail_voice.take() {
            Some(error) => Err(error),
            None => {
                self.connected = true;
                Ok(())
            }
        }
    }
    fn stop(&mut self) {
        self.connected = false;
        self.log.push("stop".into());
    }
    fn connected(&self) -> bool {
        self.connected
    }
    fn play(&mut self, cue: Cue) {
        self.log.push(format!("cue {cue:?}"));
    }
    fn start_video(&mut self, video: &'static str) -> Result<(), String> {
        self.log.push(format!("video {video}"));
        Ok(())
    }
    fn start_camera(&mut self, request: &ShareRequest) -> Result<(), String> {
        self.log.push(format!("camera {:?}", request.source_id));
        Ok(())
    }
    fn stop_camera(&mut self) {
        self.log.push("camera off".into());
    }
    fn start_screen(&mut self, request: &ShareRequest) -> Result<(), String> {
        self.log.push(format!(
            "screen {:?} audio={} layered={}",
            request.source_id, request.application_audio, request.layered
        ));
        match self.fail_screen.take() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
    fn stop_screen(&mut self) {
        self.log.push("screen off".into());
    }
    fn set_user_volume(&mut self, user_id: &str, volume: f32) {
        self.log.push(format!("volume {user_id} {volume}"));
    }
}

fn controller() -> CallController<Fake> {
    CallController::new(Fake::default(), "900".into())
}

fn op(channel: Option<&str>) -> Op4 {
    Op4 {
        guild_id: Some("100".into()),
        channel_id: channel.map(str::to_owned),
        ..Default::default()
    }
}

fn room(channel: &str) -> Target {
    Target::Room {
        server_id: "srv".into(),
        channel_id: channel.into(),
        refusal: None,
    }
}

fn nets(out: &[Out]) -> Vec<NetOut> {
    out.iter()
        .filter_map(|item| match item {
            Out::Net(net) => Some(net.clone()),
            _ => None,
        })
        .collect()
}

fn dispatches(out: &[Out]) -> Vec<(&'static str, Value)> {
    out.iter()
        .filter_map(|item| match item {
            Out::Gateway(dispatch) => Some((dispatch.event, dispatch.data.clone())),
            _ => None,
        })
        .collect()
}

fn host(out: &[Out], kind: &str) -> Vec<Value> {
    out.iter()
        .filter_map(|item| match item {
            Out::Host(event) if event.value["type"] == kind => Some(event.value.clone()),
            _ => None,
        })
        .collect()
}

fn join_request(out: &[Out]) -> u64 {
    nets(out)
        .into_iter()
        .find_map(|net| match net {
            NetOut::Join { request_id, .. } => Some(request_id),
            _ => None,
        })
        .expect("a join was sent")
}

/// Join v1 and finish it; returns the controller and the outputs of the finish.
fn joined() -> (CallController<Fake>, Vec<Out>) {
    let mut c = controller();
    let out = c.on_op4(op(Some("501")), room("v1"));
    let request = join_request(&out);
    let out = c.on_joined("v1", request, 7, "ticket", true);
    (c, out)
}

#[test]
fn op4_joins_and_the_server_answer_starts_voice_then_video() {
    let mut c = controller();
    let out = c.on_op4(op(Some("501")), room("v1"));
    assert_eq!(
        nets(&out),
        [NetOut::Join {
            server_id: "srv".into(),
            channel_id: "v1".into(),
            request_id: 2
        }]
    );
    assert_eq!(c.joining(), Some("v1"));
    assert_eq!(host(&out, "state")[0]["phase"], "joining");

    let out = c.on_joined("v1", 2, 7, "ticket", true);
    assert!(c.engine.log.contains(&"start ticket".to_string()));
    let events = dispatches(&out);
    assert_eq!(events[0].0, "VOICE_STATE_UPDATE");
    assert_eq!(events[0].1["channel_id"], "501");
    assert_eq!(events[0].1["connection_id"], "relay-7");
    assert_eq!(events[1].0, "VOICE_SERVER_UPDATE");
    assert_eq!(events[1].1["relay"], true);
    assert_eq!(events[1].1["connection_id"], "relay-7");
    let video = nets(&out)
        .into_iter()
        .find_map(|net| match net {
            NetOut::VideoTicket {
                channel_id,
                request_id,
            } => Some((channel_id, request_id)),
            _ => None,
        })
        .unwrap();
    assert_eq!(video.0, "v1");
    assert_eq!(host(&out, "state")[0]["phase"], "connected");

    c.on_video_ticket(video.1, "rtc");
    assert!(c.engine.log.contains(&"video rtc".to_string()));
}

#[test]
fn the_server_answer_carries_no_token_or_key() {
    let (_, out) = joined();
    let (_, server) = dispatches(&out)
        .into_iter()
        .find(|(event, _)| *event == "VOICE_SERVER_UPDATE")
        .unwrap();
    assert_eq!(server["token"], "relay");
    assert!(server.get("e2ee_key").is_none());
}

#[test]
fn mute_and_deafen_act_in_rust_at_once_and_tell_the_server() {
    let (mut c, _) = joined();
    c.engine.log.clear();
    let mut muted = op(Some("501"));
    muted.self_mute = true;
    let out = c.on_op4(muted, room("v1"));
    assert_eq!(c.engine.log, ["muted=true", "cue Mute"]);
    assert_eq!(
        nets(&out),
        [NetOut::State(VoiceStateOut {
            muted: true,
            ..Default::default()
        })]
    );
    assert_eq!(dispatches(&out)[0].1["self_mute"], true);

    c.engine.log.clear();
    let mut deaf = op(Some("501"));
    deaf.self_mute = true;
    deaf.self_deaf = true;
    c.on_op4(deaf, room("v1"));
    assert_eq!(c.engine.log, ["deafened=true", "cue Deafen"]);
}

#[test]
fn mute_outside_a_call_sends_nothing_to_the_server() {
    let mut c = controller();
    let mut muted = op(None);
    muted.self_mute = true;
    let out = c.on_op4(muted, Target::Leave);
    assert!(nets(&out).is_empty());
    assert!(c.muted());
    assert_eq!(c.engine.log, ["muted=true", "cue Mute"]);
}

#[test]
fn the_chosen_mute_is_applied_before_voice_starts() {
    let mut c = controller();
    let mut muted = op(Some("501"));
    muted.self_mute = true;
    let out = c.on_op4(muted, room("v1"));
    c.on_joined("v1", join_request(&out), 7, "ticket", false);
    let start = c
        .engine
        .log
        .iter()
        .position(|line| line == "start ticket")
        .unwrap();
    let mute = c
        .engine
        .log
        .iter()
        .rposition(|line| line == "muted=true")
        .unwrap();
    assert!(mute < start, "{:?}", c.engine.log);
}

#[test]
fn leaving_stops_media_plays_the_end_sound_and_clears_our_state() {
    let (mut c, _) = joined();
    c.engine.log.clear();
    let out = c.on_op4(op(None), Target::Leave);
    assert_eq!(nets(&out), [NetOut::Leave]);
    assert_eq!(c.engine.log, ["stop", "cue CallEnd"]);
    let (event, data) = &dispatches(&out)[0];
    assert_eq!(*event, "VOICE_STATE_UPDATE");
    assert_eq!(data["channel_id"], Value::Null);
    assert_eq!(c.channel(), None);
}

#[test]
fn a_refused_room_is_never_requested() {
    let mut c = controller();
    let out = c.on_op4(
        op(Some("502")),
        Target::Room {
            server_id: "srv".into(),
            channel_id: "v2".into(),
            refusal: join_refusal(&bootstrap(), "v2"),
        },
    );
    assert!(nets(&out).is_empty());
    assert!(host(&out, "error")[0]["message"]
        .as_str()
        .unwrap()
        .contains("permission"));
    assert_eq!(dispatches(&out)[0].1["channel_id"], Value::Null);
    assert_eq!(join_refusal(&bootstrap(), "v1"), None);
    assert!(join_refusal(&bootstrap(), "gone").is_some());
}

#[test]
fn switching_rooms_leaves_first_and_ignores_the_old_answer() {
    let mut c = controller();
    let first = join_request(&c.on_op4(op(Some("501")), room("v1")));
    let out = c.on_op4(op(Some("503")), room("call1"));
    let second = join_request(&out);
    assert_ne!(first, second);
    assert!(c.on_joined("v1", first, 7, "old", true).is_empty());
    assert!(!c.engine.log.contains(&"start old".to_string()));
    assert!(!c.on_joined("call1", second, 8, "new", true).is_empty());
    assert_eq!(c.channel(), Some("call1"));
}

#[test]
fn switching_from_a_joined_room_sends_leave_then_join() {
    let (mut c, _) = joined();
    let out = c.on_op4(op(Some("503")), room("call1"));
    let nets = nets(&out);
    assert_eq!(nets[0], NetOut::Leave);
    assert!(matches!(nets[1], NetOut::Join { .. }));
    assert!(c.engine.log.contains(&"cue CallEnd".to_string()));
}

#[test]
fn repeating_the_same_room_does_not_rejoin() {
    let (mut c, _) = joined();
    let out = c.on_op4(op(Some("501")), room("v1"));
    assert!(nets(&out).is_empty());
    // When Fluxer retries joining without a connection_id (for example after a
    // client timeout while Rust already joined), Rust re-sends VOICE_STATE_UPDATE
    // and VOICE_SERVER_UPDATE so Fluxer attaches to the live call.
    let events = dispatches(&out);
    assert_eq!(events[0].0, "VOICE_STATE_UPDATE");
    assert_eq!(events[0].1["connection_id"], "relay-7");
    assert_eq!(events[1].0, "VOICE_SERVER_UPDATE");
    assert_eq!(events[1].1["connection_id"], "relay-7");
}

#[test]
fn stale_connection_disconnect_while_idle_sends_leave_without_muting() {
    let mut c = controller();
    let mut disconnect = op(None);
    disconnect.connection_id = Some("relay-99".into());
    disconnect.self_mute = true;
    disconnect.self_deaf = true;
    let out = c.on_op4(disconnect, Target::Leave);
    assert_eq!(nets(&out), [NetOut::Leave]);
    assert!(!c.muted());
    assert!(!c.deafened());
}

#[test]
fn failed_video_ticket_clears_inflight_and_allows_reconnect() {
    let (mut c, out) = joined();
    let first_ticket = nets(&out)
        .into_iter()
        .find_map(|net| match net {
            NetOut::VideoTicket { request_id, .. } => Some(request_id),
            _ => None,
        })
        .unwrap();
    assert_eq!(c.video_request_id(), Some(first_ticket));
    assert!(!c.on_video_failed(first_ticket + 1));
    assert!(c.on_video_failed(first_ticket));
    assert_eq!(c.video_request_id(), None);

    let retry = c.reconnect_video(true);
    let second_ticket = nets(&retry)
        .into_iter()
        .find_map(|net| match net {
            NetOut::VideoTicket { request_id, .. } => Some(request_id),
            _ => None,
        })
        .unwrap();
    assert_ne!(first_ticket, second_ticket);
    assert_eq!(c.video_request_id(), Some(second_ticket));
}

#[test]
fn voice_that_cannot_start_leaves_and_shows_relays_reason() {
    let mut c = controller();
    c.engine.fail_voice = Some("No microphone".into());
    let out = c.on_op4(op(Some("501")), room("v1"));
    let out = c.on_joined("v1", join_request(&out), 7, "ticket", true);
    assert_eq!(nets(&out), [NetOut::Leave]);
    assert_eq!(host(&out, "error")[0]["message"], "No microphone");
    assert_eq!(c.channel(), None);
}

#[test]
fn a_join_failure_counts_only_for_the_attempt_still_waiting() {
    let mut c = controller();
    let request = join_request(&c.on_op4(op(Some("501")), room("v1")));
    assert!(c.on_join_failed("v1", request + 5, "old".into()).is_empty());
    let out = c.on_join_failed("v1", request, "Device not approved".into());
    assert_eq!(host(&out, "error")[0]["message"], "Device not approved");
    assert_eq!(c.joining(), None);
}

#[test]
fn a_call_ended_by_the_server_does_not_send_leave_again() {
    let (mut c, _) = joined();
    let out = c.on_call_failed("v1", 2, "Removed from the room".into());
    assert!(nets(&out).is_empty());
    assert_eq!(host(&out, "error")[0]["message"], "Removed from the room");
    assert_eq!(c.channel(), None);
    let (mut c, _) = joined();
    assert!(c.on_call_failed("v1", 99, "stale".into()).is_empty());
    assert!(c
        .on_left()
        .iter()
        .any(|item| matches!(item, Out::Gateway(_))));
}

#[test]
fn paused_encryption_stops_media_and_new_keys_restart_it() {
    let (mut c, _) = joined();
    let out = c.on_encryption_paused("v1", "Waiting for call keys".into());
    assert_eq!(host(&out, "state")[0]["phase"], "paused");
    assert_eq!(host(&out, "state")[0]["paused"], "Waiting for call keys");
    assert_eq!(c.channel(), Some("v1"), "the room stays chosen");
    assert!(!c.engine.connected);
    assert_eq!(
        c.set_source(false, Some(&ShareRequest::default())).len(),
        1,
        "no sharing while paused"
    );

    let out = c.on_encryption_changed("v1", "ticket2", true);
    assert!(c.engine.log.contains(&"start ticket2".to_string()));
    assert!(nets(&out)
        .iter()
        .any(|net| matches!(net, NetOut::VideoTicket { .. })));
    assert_eq!(host(&out, "state")[0]["phase"], "connected");
}

#[test]
fn a_video_ticket_for_an_older_request_is_ignored() {
    let (mut c, out) = joined();
    let ticket = nets(&out)
        .into_iter()
        .find_map(|net| match net {
            NetOut::VideoTicket { request_id, .. } => Some(request_id),
            _ => None,
        })
        .unwrap();
    assert!(c.on_video_ticket(ticket + 1, "wrong").is_empty());
    c.on_op4(op(None), Target::Leave);
    c.on_video_ticket(ticket, "late");
    assert!(!c.engine.log.iter().any(|line| line.starts_with("video")));
}

#[test]
fn sharing_needs_a_call_and_reports_the_new_state() {
    let mut c = controller();
    let out = c.set_source(false, Some(&ShareRequest::default()));
    assert!(host(&out, "error")[0]["message"]
        .as_str()
        .unwrap()
        .contains("Join"));
    assert!(c.set_source(false, None).is_empty());

    let (mut c, _) = joined();
    let request = ShareRequest {
        source_id: Some("monitor:1".into()),
        application_audio: true,
        layered: true,
    };
    let out = c.set_source(false, Some(&request));
    assert!(c
        .engine
        .log
        .contains(&"screen Some(\"monitor:1\") audio=true layered=true".to_string()));
    assert_eq!(
        nets(&out),
        [NetOut::State(VoiceStateOut {
            sharing: true,
            ..Default::default()
        })]
    );
    assert_eq!(dispatches(&out)[0].1["self_stream"], true);

    let out = c.source_ended(false);
    assert_eq!(dispatches(&out)[0].1["self_stream"], false);
    assert!(c.source_ended(false).is_empty());

    c.engine.fail_screen = Some("Window closed".into());
    let out = c.set_source(false, Some(&request));
    assert!(nets(&out).is_empty());
}

#[test]
fn user_volume_is_kept_between_silent_and_double() {
    let mut c = controller();
    c.set_user_volume("u2", 5.0);
    c.set_user_volume("u2", f32::NAN);
    c.set_user_volume("u2", 0.5);
    assert_eq!(
        c.engine.log,
        ["volume u2 2", "volume u2 1", "volume u2 0.5"]
    );
}

#[test]
fn microphone_media_calls_never_change_mute() {
    // Only op 4 decides mute and deafen; a late media call must not undo it.
    let (mut c, _) = joined();
    assert!(c.set_microphone_enabled(false).is_empty());
    assert!(!c.muted());
    assert!(c.set_microphone_enabled(true).is_empty());
    assert!(!c.muted());
}

#[test]
fn viewer_stream_keys_become_one_watch_event_per_change() {
    let (mut c, _) = joined();
    let mut watching = op(Some("501"));
    watching.viewer_stream_keys = Some(vec!["100:501:relay-8".into()]);
    let out = c.on_op4(watching.clone(), room("v1"));
    assert_eq!(
        host(&out, "watch")[0]["streams"],
        json!(["100:501:relay-8"])
    );
    assert!(host(&c.on_op4(watching, room("v1")), "watch").is_empty());
}

fn peer_target(call: Option<PrivateCall>) -> Target {
    Target::Peer {
        server_id: "srv".into(),
        peer: "u2".into(),
        own_user_id: "u1".into(),
        call,
    }
}

#[test]
fn calling_a_friend_starts_a_private_call_and_joins_when_accepted() {
    let mut c = controller();
    let out = c.on_op4(op(Some("700")), peer_target(None));
    assert_eq!(
        nets(&out),
        [NetOut::PrivateCall {
            server_id: "srv".into(),
            call_id: None,
            body: json!({"peer_id": "u2"})
        }]
    );
    assert_eq!(host(&out, "state")[0]["phase"], "ringing");
    assert_eq!(c.ringing_peer(), Some(("srv", "u2")));

    // The server answers with the ringing call, then the friend accepts.
    assert!(nets(&c.on_private_call_reply(&call("k1", "u1", "u2", "ringing"))).is_empty());
    assert!(nets(&c.on_calls(&[call("k1", "u1", "u2", "ringing")], NOW)).is_empty());
    let out = c.on_calls(&[call("k1", "u1", "u2", "accepted")], NOW);
    assert_eq!(
        nets(&out),
        [NetOut::Join {
            server_id: "srv".into(),
            channel_id: "call1".into(),
            request_id: 2
        }]
    );
    let out = c.on_joined("call1", 2, 9, "ticket", false);
    assert_eq!(
        dispatches(&out)[0].1["channel_id"],
        "700",
        "shown on the direct conversation"
    );
    assert_eq!(dispatches(&out)[0].1["guild_id"], Value::Null);

    // Hanging up ends the call for both.
    let out = c.on_op4(op(None), Target::Leave);
    assert_eq!(
        nets(&out),
        [
            NetOut::PrivateCall {
                server_id: "srv".into(),
                call_id: Some("k1".into()),
                body: json!({"action": "end"})
            },
            NetOut::Leave
        ]
    );
}

#[test]
fn answering_accepts_first_and_joins_when_the_server_agrees() {
    let mut c = controller();
    let incoming = call("k1", "u2", "u1", "ringing");
    let out = c.on_op4(op(Some("700")), peer_target(Some(incoming.clone())));
    assert_eq!(
        nets(&out),
        [NetOut::PrivateCall {
            server_id: "srv".into(),
            call_id: Some("k1".into()),
            body: json!({"action": "accept"})
        }]
    );
    let out = c.on_private_call_reply(&call("k1", "u2", "u1", "accepted"));
    assert!(matches!(nets(&out)[0], NetOut::Join { .. }));
}

#[test]
fn an_accepted_call_is_joined_directly() {
    let mut c = controller();
    let out = c.on_op4(
        op(Some("700")),
        peer_target(Some(call("k1", "u2", "u1", "accepted"))),
    );
    assert!(matches!(nets(&out)[0], NetOut::Join { .. }));
}

#[test]
fn hanging_up_while_ringing_cancels_our_call_and_declines_theirs() {
    let mut c = controller();
    c.on_op4(
        op(Some("700")),
        peer_target(Some(call("k1", "u1", "u2", "ringing"))),
    );
    let out = c.on_op4(op(None), Target::Leave);
    assert_eq!(
        nets(&out),
        [NetOut::PrivateCall {
            server_id: "srv".into(),
            call_id: Some("k1".into()),
            body: json!({"action": "cancel"})
        }]
    );

    let mut c = controller();
    c.on_op4(
        op(Some("700")),
        peer_target(Some(call("k2", "u2", "u1", "ringing"))),
    );
    let out = c.on_op4(op(None), Target::Leave);
    assert!(nets(&out).contains(&NetOut::PrivateCall {
        server_id: "srv".into(),
        call_id: Some("k2".into()),
        body: json!({"action": "decline"})
    }));
}

#[test]
fn hanging_up_before_the_server_answered_cancels_when_it_does() {
    let mut c = controller();
    c.on_op4(op(Some("700")), peer_target(None));
    let out = c.on_op4(op(None), Target::Leave);
    assert!(nets(&out).is_empty());
    let out = c.on_private_call_reply(&call("k1", "u1", "u2", "ringing"));
    assert_eq!(
        nets(&out),
        [NetOut::PrivateCall {
            server_id: "srv".into(),
            call_id: Some("k1".into()),
            body: json!({"action": "cancel"})
        }]
    );
}

#[test]
fn a_declined_call_tells_the_page_and_stops_ringing() {
    let mut c = controller();
    c.on_op4(
        op(Some("700")),
        peer_target(Some(call("k1", "u1", "u2", "ringing"))),
    );
    let out = c.on_calls(&[call("k1", "u1", "u2", "declined")], NOW);
    assert_eq!(
        host(&out, "error")[0]["message"],
        "The call was not answered."
    );
    assert_eq!(c.ringing_peer(), None);
    assert_eq!(dispatches(&out)[0].1["channel_id"], Value::Null);
}

#[test]
fn speaking_is_sent_only_when_it_changes() {
    let mut tracker = SpeakingTracker::default();
    assert!(tracker.update(vec![]).is_none());
    let event = tracker
        .update(vec!["2".into(), "1".into(), "2".into()])
        .unwrap();
    assert_eq!(event.value["users"], json!(["1", "2"]));
    assert!(tracker.update(vec!["1".into(), "2".into()]).is_none());
}

#[test]
fn op4_parses_fluxers_payload() {
    let parsed = Op4::parse(&json!({
        "guild_id": "1", "channel_id": "2", "self_mute": true, "self_deaf": false,
        "self_video": false, "self_stream": false, "connection_id": null,
        "is_mobile": false, "viewer_stream_keys": ["a", 3, "b"]
    }))
    .unwrap();
    assert_eq!(parsed.guild_id.as_deref(), Some("1"));
    assert_eq!(parsed.channel_id.as_deref(), Some("2"));
    assert!(parsed.self_mute);
    assert_eq!(
        parsed.viewer_stream_keys,
        Some(vec!["a".into(), "b".into()])
    );
    let leave = Op4::parse(&json!({"guild_id": null, "channel_id": null})).unwrap();
    assert_eq!(leave.channel_id, None);
    assert!(Op4::parse(&json!({"channel_id": 5})).is_err());
}

#[test]
fn channel_snowflakes_resolve_to_rooms_and_direct_conversations() {
    let (_dir, mut ids) = map();
    let voice = scope().channel_id(&mut ids, "v1");
    let dm = dm_channel(&scope(), &mut ids, "u2");
    assert_eq!(
        resolve_channel(&ids, &voice),
        Some(VoiceTarget::Room {
            server_id: "srv".into(),
            channel_id: "v1".into()
        })
    );
    assert_eq!(
        resolve_channel(&ids, &dm),
        Some(VoiceTarget::Peer {
            server_id: "srv".into(),
            peer: "u2".into()
        })
    );
    assert_eq!(resolve_channel(&ids, "12345"), None);
}

// ---- host calls ----

#[test]
fn host_calls_parse_and_reject_bad_params() {
    use host::{parse, DeviceKind, HostCall};
    assert_eq!(parse("audio.get", &json!({})), Ok(None), "not voice's");
    assert_eq!(
        parse("call.setMicrophoneEnabled", &json!({"enabled": false})),
        Ok(Some(HostCall::SetMicrophoneEnabled(false)))
    );
    assert!(parse("call.setMicrophoneEnabled", &json!({})).is_err());
    assert!(parse("call.startScreen", &json!({})).is_err());
    assert_eq!(
        parse(
            "call.startScreen",
            &json!({"sourceId": "window:9", "applicationAudio": true})
        ),
        Ok(Some(HostCall::StartScreen(ShareRequest {
            source_id: Some("window:9".into()),
            application_audio: true,
            layered: false
        })))
    );
    assert_eq!(
        parse("call.setUserVolume", &json!({"userId": "5", "volume": 9})),
        Ok(Some(HostCall::SetUserVolume {
            user: "5".into(),
            volume: 2.0
        }))
    );
    assert_eq!(
        parse(
            "devices.select",
            &json!({"kind": "output", "id": "default"})
        ),
        Ok(Some(HostCall::DevicesSelect {
            kind: DeviceKind::Output,
            id: None
        }))
    );
    assert!(parse("devices.select", &json!({"kind": "speaker"})).is_err());
    assert!(parse("call.setWhisperTargets", &json!({"users": vec!["1"; 101]})).is_err());
    assert_eq!(
        parse("call.userVolumes", &json!({"users": ["5", 6, "7"]})),
        Ok(Some(HostCall::UserVolumes(vec!["5".into(), "7".into()])))
    );
    assert!(parse("call.userVolumes", &json!({})).is_err());
    assert_eq!(
        parse("call.frameAck", &json!({"stream": "5:camera", "slot": 2})),
        Ok(Some(HostCall::FrameAck {
            stream: "5:camera".into(),
            slot: 2
        }))
    );
}

#[test]
fn device_inventory_has_fluxers_shape() {
    let device = |id: &str, default| host::Device {
        id: id.into(),
        label: format!("Device {id}"),
        is_default: default,
        bluetooth: id == "out2",
    };
    let value = host::device_inventory(
        &[device("in1", true)],
        &[device("out1", false), device("out2", true)],
        &[device("cam1", false)],
        [Some("in1"), None, Some("cam1")],
    );
    assert_eq!(
        value["audioInputs"][0],
        json!({"deviceId": "in1", "label": "Device in1", "isDefault": true})
    );
    assert_eq!(value["audioOutputs"].as_array().unwrap().len(), 2);
    assert_eq!(
        value["cameras"][0],
        json!({"deviceId": "cam1", "label": "Device cam1"})
    );
    assert_eq!(value["selectedAudioOutputId"], Value::Null);
    assert_eq!(value["selectedCameraId"], "cam1");
    // Relay's settings tab shape in the same answer.
    assert_eq!(
        value["inputs"],
        json!([{"name": "in1", "label": "Device in1", "bluetooth": false}])
    );
    assert_eq!(
        value["outputs"][1],
        json!({"name": "out2", "label": "Device out2", "bluetooth": true})
    );
}

// ---- frames ----

#[test]
fn frame_slots_are_posted_once_reused_and_dropped_when_all_are_busy() {
    use frames::{Frames, Write};
    let mut f = Frames::default();
    let stream = frames::stream_key("5", true);
    assert_eq!(stream, "5:camera");
    assert_eq!(
        f.begin(&stream, 100),
        Write::Post {
            slot: 0,
            bytes: 100
        }
    );
    assert_eq!(
        f.begin(&stream, 100),
        Write::Post {
            slot: 1,
            bytes: 100
        }
    );
    assert_eq!(
        f.begin(&stream, 100),
        Write::Post {
            slot: 2,
            bytes: 100
        }
    );
    assert_eq!(
        f.begin(&stream, 100),
        Write::Drop,
        "the page has not caught up"
    );
    assert_eq!(f.dropped(&stream), 1);
    f.ack(&stream, 0);
    assert_eq!(f.begin(&stream, 100), Write::Reuse(0));
    f.ack(&stream, 1);
    assert_eq!(
        f.begin(&stream, 400),
        Write::Post {
            slot: 1,
            bytes: 400
        },
        "a bigger frame needs a bigger buffer"
    );
    f.ack(&stream, 9);
    f.ack("other", 0);
    assert_eq!(f.begin(&stream, 0), Write::Drop);
    assert_eq!(f.begin(&stream, frames::MAX_FRAME_BYTES + 1), Write::Drop);
    assert!(f.end(&stream));
    assert_eq!(
        f.begin(&stream, 100),
        Write::Post {
            slot: 0,
            bytes: 100
        }
    );
}

#[test]
fn frame_streams_are_capped() {
    use frames::{Frames, Write, MAX_STREAMS};
    let mut f = Frames::default();
    for user in 0..MAX_STREAMS {
        assert_ne!(
            f.begin(&frames::stream_key(&user.to_string(), false), 10),
            Write::Drop
        );
    }
    assert_eq!(f.begin("late:screen", 10), Write::Drop);
}

#[test]
fn frame_events_name_the_slot_and_size() {
    let event = frames::frame_event("5:screen", 2, 1920, 1080, 33);
    assert_eq!(event.to_json()["topic"], "call");
    assert_eq!(event.value["slot"], 2);
    assert_eq!(event.value["format"], "RGBA");
    let stream = frames::stream_event("5:screen", "5", false, true);
    assert_eq!(stream.value["source"], "screen_share");
}

// ---- REST ----

fn request(method: &str, path: &str) -> Request {
    Request {
        method: method.into(),
        path: path.into(),
        query: Vec::new(),
        body: Value::Null,
        raw: Vec::new(),
    }
}

#[test]
fn call_routes_map_to_private_calls() {
    let (_dir, mut ids) = map();
    let dm = dm_channel(&scope(), &mut ids, "u2");
    let voice = scope().channel_id(&mut ids, "v1");
    let plan = |method: &str, path: String| rest::route(&request(method, &path), &ids);
    assert_eq!(
        plan("POST", format!("/channels/{dm}/call/ring")),
        Some(rest::Plan::Ring {
            server_id: "srv".into(),
            peer: "u2".into()
        })
    );
    assert_eq!(
        plan("POST", format!("/channels/{dm}/call/stop-ringing")),
        Some(rest::Plan::StopRinging {
            server_id: "srv".into(),
            peer: "u2".into()
        })
    );
    assert_eq!(
        plan("GET", format!("/channels/{dm}/call")),
        Some(rest::Plan::Eligibility {
            server_id: "srv".into(),
            peer: "u2".into()
        })
    );
    match plan("POST", format!("/channels/{voice}/call/ring")) {
        Some(rest::Plan::Now(response)) => assert_eq!(response.status, 400),
        other => panic!("{other:?}"),
    }
    match plan("GET", format!("/channels/{voice}/rtc-regions")) {
        Some(rest::Plan::Now(response)) => assert_eq!(response.body, json!([])),
        other => panic!("{other:?}"),
    }
    match plan("GET", "/streams/1:2:3/preview".into()) {
        Some(rest::Plan::Now(response)) => assert_eq!(response.status, 404),
        other => panic!("{other:?}"),
    }
    assert_eq!(
        plan("GET", format!("/channels/{voice}/messages")),
        None,
        "messaging's"
    );
}

#[test]
fn only_friends_on_servers_with_private_calls_can_ring() {
    let mut boot = bootstrap();
    assert!(rest::ringable(&boot, "u2"));
    assert!(!rest::ringable(&boot, "u3"));
    boot.social.blocked.push("u2".into());
    assert!(!rest::ringable(&boot, "u2"));
    let mut boot = bootstrap();
    boot.capabilities.clear();
    assert!(!rest::ringable(&boot, "u2"));
}

mod extras_tests {
    use crate::voice::extras::{connection_event, Extras, ExtrasTracker, LineQuality};
    use crate::voice::host::{parse, HostCall};
    use serde_json::json;

    #[test]
    fn the_connection_line_carries_relays_own_words() {
        let event = connection_event(
            "Tailscale · direct · 12 ms",
            LineQuality::Good,
            "Voice goes straight to the other PC.",
        );
        assert_eq!(
            event.to_json(),
            json!({"kind": "event", "topic": "call", "value": {
                "type": "connection",
                "headline": "Tailscale · direct · 12 ms",
                "quality": "good",
                "explanation": "Voice goes straight to the other PC.",
            }})
        );
    }

    #[test]
    fn extras_are_sent_only_when_they_change() {
        let mut tracker = ExtrasTracker::default();
        let mut extras = Extras {
            whisper_enabled: true,
            whisper_key: "F8".into(),
            ..Extras::default()
        };
        let first = tracker.update(extras.clone()).expect("first is sent");
        assert_eq!(first.value["whisper"]["key"], "F8");
        assert_eq!(
            first.value["share"],
            json!({"applicationAudio": false, "layered": false})
        );
        assert!(tracker.update(extras.clone()).is_none());
        extras.priority.push("123".into());
        let changed = tracker.update(extras.clone()).expect("change is sent");
        assert_eq!(changed.value["priority"], json!(["123"]));
        tracker.reset();
        assert!(tracker.update(extras).is_some());
    }

    #[test]
    fn priority_is_set_per_person() {
        assert_eq!(
            parse("call.setPriority", &json!({"userId": "42", "on": true})).unwrap(),
            Some(HostCall::SetPriority {
                user: "42".into(),
                on: true
            })
        );
        assert_eq!(
            parse("call.setPriority", &json!({"userId": "42"})).unwrap(),
            Some(HostCall::SetPriority {
                user: "42".into(),
                on: false
            })
        );
        assert!(parse("call.setPriority", &json!({"on": true})).is_err());
        assert_eq!(
            parse("call.setPriorityUsers", &json!({"users": []})).unwrap(),
            None
        );
    }
}
