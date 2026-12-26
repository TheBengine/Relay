//! A whole call's video against a real local SFU: people joining and leaving,
//! a screen that does not move, and the picture quality a share settles at.
//! Generated pixels only. Run with scripts/test-rtc-linux.py or test-rtc.py.
use super::*;
use crate::capture::CaptureQuality;

fn fixture() -> Value {
    let file = std::env::var("RELAY_RTC_TEST_TICKETS").unwrap();
    serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap()
}

async fn enter(fixture: &Value, name: &str) -> RtcTicket {
    let base = fixture["base"].as_str().unwrap();
    let token = fixture["users"][name]["session"]["token"].as_str().unwrap();
    let room = json!({"channel_id": fixture["room_id"]});
    api(base, token, "/api/voice/join", room.clone()).await;
    serde_json::from_value(api(base, token, "/api/rtc/token", room).await).unwrap()
}

/// The room's keys in `epoch`, held by `members`.
fn epoch_keys(fixture: &Value, local: &str, epoch: u64, members: &[&str]) -> Arc<CallKeys> {
    let base = fixture_call_keys(fixture, "alice");
    let id = |name: &str| fixture["users"][name]["session"]["user"]["id"].as_str().unwrap().to_owned();
    let sender_keys = members
        .iter()
        .enumerate()
        .map(|(index, name)| {
            let byte = (epoch * 16 + index as u64 + 1) as u8;
            let keys = crate::e2ee::SenderKeys {
                device_id: format!("owned-device-{name}"),
                opus: zeroize::Zeroizing::new([byte; 32]),
                rtc: zeroize::Zeroizing::new([byte.wrapping_add(128); 32]),
            };
            (id(name), keys)
        })
        .collect();
    Arc::new(CallKeys {
        group_id: base.group_id.clone(),
        scope: base.scope.clone(),
        epoch,
        local_user_id: id(local),
        local_device_id: format!("owned-device-{local}"),
        sender_keys,
        voice_replay: std::sync::Mutex::default(),
    })
}

fn page(id: &str) -> CaptureSource {
    CaptureSource {
        id: id.into(),
        name: "Owned generated page".into(),
        kind: crate::capture::SourceKind::Window,
        width: 1280,
        height: 720,
    }
}

fn software(quality: CaptureQuality, fps: u32) -> CaptureOptions {
    CaptureOptions { quality, fps, codec: VideoCodecPreference::Software, ..Default::default() }
}

fn healthy(sessions: &[&RtcSession]) {
    for session in sessions {
        if let Some(error) = session.take_error() {
            panic!("video failed: {error}");
        }
        assert!(session.is_active(), "video connection ended");
    }
}

/// Watch `viewer` for `time`; the longest time without a new picture.
async fn longest_gap(viewer: &RtcSession, sessions: &[&RtcSession], time: Duration) -> Duration {
    let start = Instant::now();
    let (mut count, mut since, mut longest) = (viewer.decoded_frames(), start, Duration::ZERO);
    while start.elapsed() < time {
        tokio::time::sleep(Duration::from_millis(5)).await;
        healthy(sessions);
        let now = viewer.decoded_frames();
        if now != count {
            count = now;
            longest = longest.max(since.elapsed());
            since = Instant::now();
        }
    }
    longest.max(since.elapsed())
}

async fn until(what: &str, seconds: u64, mut done: impl FnMut() -> bool) -> Duration {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(seconds), "{what} took over {seconds} s");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    start.elapsed()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "Explicit local SFU; generated frames only"]
async fn actual_share_keeps_running_while_people_join_and_leave() {
    let _serial = SFU_TEST_LOCK.lock().await;
    let fixture = fixture();
    let connect = |ticket, name: &str, epoch, members: &[&str]| {
        RtcSession::connect_with(ticket, Context::default(), epoch_keys(&fixture, name, epoch, members), true).unwrap()
    };
    let mut alice = connect(enter(&fixture, "alice").await, "alice", 1, &["alice", "bob"]);
    let mut bob = connect(enter(&fixture, "bob").await, "bob", 1, &["alice", "bob"]);
    wait_active(&alice).await;
    wait_active(&bob).await;
    alice.start_screen(page("relay-owned-moving-fixture"), software(CaptureQuality::P480, 30)).unwrap();
    until("the first picture", 10, || bob.decoded_frames() > 15).await;

    // Eve joins: new keys for all three, a little apart as over a network.
    let everyone = ["alice", "bob", "eve"];
    let mut eve = connect(enter(&fixture, "eve").await, "eve", 2, &everyone);
    assert!(alice.rotate_keys(epoch_keys(&fixture, "alice", 2, &everyone), false));
    let joined = Instant::now();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(bob.rotate_keys(epoch_keys(&fixture, "bob", 2, &everyone), false));
    let newcomer = async {
        wait_active(&eve).await;
        until("the newcomer's first picture", 10, || eve.decoded_frames() > 0).await;
        joined.elapsed()
    };
    let viewers = [&alice, &bob];
    let (gap, first) = tokio::join!(longest_gap(&bob, &viewers, Duration::from_secs(4)), newcomer);
    println!("measure join: longest pause for a viewer {} ms", gap.as_millis());
    println!("measure join: newcomer sees the share after {} ms", first.as_millis());
    assert!(gap < Duration::from_millis(700), "a join paused the share for {gap:?}");
    // The first epoch is forgotten ten seconds after the join.
    let gap = longest_gap(&bob, &[&alice, &bob, &eve], Duration::from_secs(9)).await;
    assert!(gap < Duration::from_millis(700), "forgetting old keys paused the share for {gap:?}");

    // Eve leaves: both directions pause, then run on keys Eve does not have.
    assert!(alice.hold_keys() && bob.hold_keys());
    tokio::time::sleep(Duration::from_millis(150)).await;
    let (bob_held, eve_held) = (bob.decoded_frames(), eve.decoded_frames());
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(bob.decoded_frames(), bob_held, "something was shown while held");
    let pair = ["alice", "bob"];
    let resumed = Instant::now();
    assert!(alice.rotate_keys(epoch_keys(&fixture, "alice", 3, &pair), true));
    assert!(bob.rotate_keys(epoch_keys(&fixture, "bob", 3, &pair), true));
    until("the picture after a leave", 5, || bob.decoded_frames() > bob_held).await;
    let back = resumed.elapsed();
    println!("measure leave: picture back {} ms after the new keys", back.as_millis());
    assert!(back < Duration::from_millis(1500), "no key frame followed the new keys: {back:?}");
    let gap = longest_gap(&bob, &[&alice, &bob], Duration::from_secs(3)).await;
    println!("measure leave: longest pause afterwards {} ms", gap.as_millis());
    assert!(gap < Duration::from_millis(700));
    assert_eq!(eve.decoded_frames(), eve_held, "someone who left still saw the share");
    assert!(alice.is_sharing(false), "the share never stopped");
    for session in [&mut eve, &mut alice, &mut bob] {
        close_controller(session).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "Explicit local SFU; generated frames only"]
async fn actual_still_screen_stays_visible_and_reaches_a_newcomer() {
    let _serial = SFU_TEST_LOCK.lock().await;
    let fixture = fixture();
    let mut alice = RtcSession::connect(enter(&fixture, "alice").await, Context::default(), fixture_call_keys(&fixture, "alice")).unwrap();
    let mut bob = RtcSession::connect(enter(&fixture, "bob").await, Context::default(), fixture_call_keys(&fixture, "bob")).unwrap();
    wait_active(&alice).await;
    wait_active(&bob).await;
    alice.start_screen(page("relay-owned-still-fixture"), software(CaptureQuality::P720, 30)).unwrap();
    let first = until("the first picture", 10, || !bob.frames().is_empty()).await;
    println!("measure still: first picture after {} ms", first.as_millis());
    for _ in 0..80 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        healthy(&[&alice, &bob]);
        assert!(!bob.frames().is_empty(), "a still screen disappeared");
    }
    close_controller(&mut bob).await;
    let mut bob = RtcSession::connect(enter(&fixture, "bob").await, Context::default(), fixture_call_keys(&fixture, "bob")).unwrap();
    wait_active(&bob).await;
    let late = until("a newcomer's picture", 5, || !bob.frames().is_empty()).await;
    println!("measure still: newcomer's first picture after {} ms", late.as_millis());
    for session in [&mut alice, &mut bob] {
        close_controller(session).await;
    }
}

/// What a share settles at on a fast connection, with the voice worker's
/// detector running beside it as in a call where everyone is heard well.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "Explicit local SFU; generated frames only"]
async fn actual_share_reaches_the_chosen_quality_on_a_good_connection() {
    let _serial = SFU_TEST_LOCK.lock().await;
    let fixture = fixture();
    let joined = Instant::now();
    let mut alice = RtcSession::connect(enter(&fixture, "alice").await, Context::default(), fixture_call_keys(&fixture, "alice")).unwrap();
    let mut bob = RtcSession::connect(enter(&fixture, "bob").await, Context::default(), fixture_call_keys(&fixture, "bob")).unwrap();
    wait_active(&alice).await;
    wait_active(&bob).await;
    let options = CaptureOptions { adaptive_video: false, ..software(CaptureQuality::P1080, 15) };
    alice.start_screen(page("relay-owned-moving-fixture"), options).unwrap();
    let start = Instant::now();
    let clean = crate::voice_quality::Quality { loss_percent: 0.0, late_percent: 0.0, jitter_ms: 2.0, expected: 500 };
    let mut detector = crate::voice_priority::Detector::default();
    let (mut limited, mut ticks, mut last) = (0, 0, String::new());
    while start.elapsed() < Duration::from_secs(30) {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let on = detector.observe_live(Some(clean), Instant::now(), joined);
        crate::voice_priority::publish(on);
        ticks += 1;
        limited += u32::from(on);
        healthy(&[&alice, &bob]);
        let Some(diagnostics) = alice.source_diagnostics(false) else { continue };
        let line = format!("{:?} {:?} Mbit/s voice_first={on}", diagnostics.sent, diagnostics.outbound_mbps);
        if line != last {
            println!("measure quality {:>5} ms: {line}", start.elapsed().as_millis());
            last = line;
        }
    }
    crate::voice_priority::publish(false);
    let sent = alice.source_diagnostics(false).unwrap().sent;
    for session in [&mut alice, &mut bob] {
        close_controller(session).await;
    }
    println!("measure quality: limited for voice {} % of the time", limited * 100 / ticks);
    assert_eq!(limited, 0, "a good call lowered the share to protect voice");
    assert_eq!(sent.map(|sent| (sent.width, sent.height)), Some((1920, 1080)));
}

/// What Bob sees each second of a 60 Hz screen, at both ordinary choices. Only
/// an optimised build (`--profile fast`) has time to encode this many.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "Explicit local SFU, optimised build; generated frames only"]
async fn actual_share_keeps_the_chosen_rate() {
    let _serial = SFU_TEST_LOCK.lock().await;
    let fixture = fixture();
    let mut alice = RtcSession::connect(enter(&fixture, "alice").await, Context::default(), fixture_call_keys(&fixture, "alice")).unwrap();
    let mut bob = RtcSession::connect(enter(&fixture, "bob").await, Context::default(), fixture_call_keys(&fixture, "bob")).unwrap();
    wait_active(&alice).await;
    wait_active(&bob).await;
    let mut seen = Vec::new();
    for fps in [60, 30] {
        let options = CaptureOptions { adaptive_video: false, ..software(CaptureQuality::P720, fps) };
        alice.start_screen(page("relay-owned-60-hz-fixture"), options).unwrap();
        let before = bob.decoded_frames();
        until("the first picture", 15, || bob.decoded_frames() > before).await;
        tokio::time::sleep(Duration::from_secs(3)).await;
        let (before, start) = (bob.decoded_frames(), Instant::now());
        let gap = longest_gap(&bob, &[&alice, &bob], Duration::from_secs(10)).await;
        let rate = (bob.decoded_frames() - before) as f64 / start.elapsed().as_secs_f64();
        let diagnostics = alice.source_diagnostics(false).unwrap();
        println!(
            "measure rate: {fps} chosen, {:.1} captured, {:.1} sent, {rate:.1} seen, longest wait {} ms, {} dropped",
            diagnostics.delivered_fps, diagnostics.sent.map_or(0.0, |sent| sent.fps), gap.as_millis(), diagnostics.dropped_frames,
        );
        seen.push((fps, rate));
        alice.stop_screen();
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    for session in [&mut alice, &mut bob] {
        close_controller(session).await;
    }
    for (fps, rate) in seen {
        assert!(rate > f64::from(fps) * 0.97, "{rate:.1} pictures a second of {fps}");
    }
}

/// Bob's way from the video server takes less than Alice's share wants to send.
/// Run in a network of its own, which the script makes slow:
/// `unshare -n python3 scripts/test-rtc-linux.py --viewers-take 400 ...`
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "Explicit local SFU behind a slow line; generated frames only"]
async fn actual_share_comes_down_to_what_a_slow_viewer_takes() {
    let _serial = SFU_TEST_LOCK.lock().await;
    let fixture = fixture();
    let mut alice = RtcSession::connect(enter(&fixture, "alice").await, Context::default(), fixture_call_keys(&fixture, "alice")).unwrap();
    let mut bob = RtcSession::connect(enter(&fixture, "bob").await, Context::default(), fixture_call_keys(&fixture, "bob")).unwrap();
    wait_active(&alice).await;
    wait_active(&bob).await;
    let options = CaptureOptions {
        adaptive_video: std::env::var_os("RELAY_TEST_FIXED_SHARE").is_none(),
        bitrate: crate::capture::VideoBitrate::Mbps1,
        ..software(CaptureQuality::P480, 15)
    };
    alice.start_screen(page("relay-owned-moving-fixture"), options).unwrap();
    let (mut pictures, mut longest) = (0, Duration::ZERO);
    for part in 1..=10 {
        let before = bob.decoded_frames();
        let gap = longest_gap(&bob, &[&alice, &bob], Duration::from_secs(5)).await;
        let shown = bob.decoded_frames() - before;
        let diagnostics = alice.source_diagnostics(false).unwrap_or_default();
        println!(
            "measure slow viewer {:>2} s: {:>3} pictures, longest wait {:>4} ms, sent {:.2} Mbit/s, {:?}, {}",
            part * 5, shown, gap.as_millis(), diagnostics.outbound_mbps.unwrap_or_default(),
            diagnostics.sent.map(|sent| (sent.width, sent.height)), diagnostics.adaptive_output.unwrap_or_default(),
        );
        if part > 7 {
            pictures += shown;
            longest = longest.max(gap);
        }
    }
    for session in [&mut alice, &mut bob] {
        close_controller(session).await;
    }
    // Every picture of this page is new all over. Without following the viewer
    // there is one in the whole minute.
    assert!(pictures >= 15, "only {pictures} pictures in the last 15 s");
    assert!(longest < Duration::from_secs(2), "{longest:?} without a new picture");
}

/// Bob is behind a relay which takes 500 kbit/s, voice included, and the page
/// needs more now and then. scripts/test-rtc-linux.py --friend-behind-relay puts
/// the real relay-iroh between him and the server.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
#[ignore = "Explicit local SFU behind relay-iroh; generated frames only"]
async fn actual_share_does_not_freeze_behind_a_relay() {
    let _serial = SFU_TEST_LOCK.lock().await;
    let fixture = fixture();
    let mut alice = RtcSession::connect(enter(&fixture, "alice").await, Context::default(), fixture_call_keys(&fixture, "alice")).unwrap();
    wait_active(&alice).await;
    let options = CaptureOptions { adaptive_video: true, ..software(CaptureQuality::P720, 15) };
    alice.start_screen(page("relay-owned-busy-fixture"), options).unwrap();
    tokio::time::sleep(Duration::from_secs(3)).await;
    std::fs::write(std::env::var("RELAY_TEST_SLOW_NOW").unwrap(), "").unwrap();
    // The friend asks for everything through relay-iroh.
    let mut friends = fixture.clone();
    friends["base"] = std::fs::read_to_string(std::env::var("RELAY_TEST_ROUTE").unwrap()).unwrap().into();
    let mut bob = RtcSession::connect(enter(&friends, "bob").await, Context::default(), fixture_call_keys(&fixture, "bob")).unwrap();
    wait_active(&bob).await;
    // As the app of the one who shares listens to the server.
    let listening = {
        use tungstenite::client::IntoClientRequest;
        let base = fixture["base"].as_str().unwrap().replacen("http", "ws", 1);
        let mut request = format!("{base}/api/events").into_client_request().unwrap();
        let token = fixture["users"]["alice"]["session"]["token"].as_str().unwrap();
        request.headers_mut().insert("authorization", format!("Bearer {token}").parse().unwrap());
        std::thread::spawn(move || {
            let (mut socket, _) = tungstenite::connect(request).unwrap();
            while let Ok(message) = socket.read() {
                let tungstenite::Message::Text(text) = message else { continue };
                let event: relay_protocol::Event = serde_json::from_str(&text).unwrap();
                if event.kind == relay_protocol::VIEWER_BEHIND_EVENT {
                    println!("measure event {:?}", event.kbit);
                    crate::voice_priority::report_viewer_behind(event.kbit.unwrap());
                }
            }
        })
    };
    let mut waits = Vec::new();
    // Everything on the page moves from second 32 to 40.
    for part in 1..=12 {
        if part % 4 == 1 {
            // The server ends calls it hears nothing from for a minute.
            for name in ["alice", "bob"] {
                let token = fixture["users"][name]["session"]["token"].as_str().unwrap().to_owned();
                let url = format!("{}/api/voice/state", fixture["base"].as_str().unwrap());
                let state = json!({"muted": false, "deafened": false, "sharing": name == "alice", "camera": false});
                tokio::task::spawn_blocking(move || {
                    let answer = reqwest::blocking::Client::new().post(url).bearer_auth(token).json(&state).send();
                    answer.unwrap().error_for_status().unwrap();
                }).await.unwrap();
            }
        }
        let before = bob.decoded_frames();
        let gap = longest_gap(&bob, &[&alice, &bob], Duration::from_secs(5)).await;
        let diagnostics = alice.source_diagnostics(false).unwrap_or_default();
        println!(
            "measure {:>3} s: {:>3} pictures, longest wait {:>4} ms, sent {:.2} Mbit/s, {:?}, {}",
            part * 5, bob.decoded_frames() - before, gap.as_millis(), diagnostics.outbound_mbps.unwrap_or_default(),
            diagnostics.sent.map(|sent| (sent.width, sent.height)), diagnostics.adaptive_output.unwrap_or_default(),
        );
        // While a friend joins, a full picture has to get through the slow line
        // first. That takes up to 10 s.
        if part > 2 {
            waits.push(gap);
        }
    }
    drop(listening);
    for session in [&mut alice, &mut bob] {
        close_controller(session).await;
    }
    let longest = waits.iter().max().unwrap();
    // Seen: 0.8 s at most as it is, 1.9 to 4.3 s when the one who shares is not
    // told that pictures wait.
    assert!(*longest < Duration::from_millis(1500), "{longest:?} without a new picture");
}

/// Everyone here has a perfect line. Whoever opens the share needs a key frame,
/// and asks for it more than once; that says nothing about their line. First Bob
/// opens the window again and again, then he leaves the call and comes back.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "Explicit local SFU, optimised build; generated frames only"]
async fn actual_share_keeps_its_quality_when_viewers_open_it() {
    let _serial = SFU_TEST_LOCK.lock().await;
    let fixture = fixture();
    let mut alice = RtcSession::connect(enter(&fixture, "alice").await, Context::default(), fixture_call_keys(&fixture, "alice")).unwrap();
    let mut bob = RtcSession::connect(enter(&fixture, "bob").await, Context::default(), fixture_call_keys(&fixture, "bob")).unwrap();
    wait_active(&alice).await;
    wait_active(&bob).await;
    let options = CaptureOptions { adaptive_video: true, ..software(CaptureQuality::P720, 30) };
    alice.start_screen(page("relay-owned-busy-fixture"), options).unwrap();
    until("the share", 10, || bob.decoded_frames() > 0).await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    let mut lowered = Vec::new();
    for opening in 1..=8u64 {
        let again = opening > 5;
        if again {
            close_controller(&mut bob).await;
        } else {
            bob.set_video_visible(false);
        }
        // Openings fall differently between the samples taken every two seconds.
        tokio::time::sleep(Duration::from_millis(500 + opening * 170)).await;
        let start = Instant::now();
        if again {
            bob = RtcSession::connect(enter(&fixture, "bob").await, Context::default(), fixture_call_keys(&fixture, "bob")).unwrap();
        } else {
            bob.set_video_visible(true);
        }
        let before = bob.decoded_frames();
        until("the share", 10, || bob.decoded_frames() > before).await;
        let first = start.elapsed();
        tokio::time::sleep(Duration::from_millis(4_500)).await;
        healthy(&[&alice, &bob]);
        let output = alice.source_diagnostics(false).unwrap().adaptive_output.unwrap_or_default();
        println!("measure opening {opening}: first picture after {} ms, {output}", first.as_millis());
        if output.contains("slow connection") {
            lowered.push(opening);
        }
    }
    for session in [&mut alice, &mut bob] {
        close_controller(session).await;
    }
    assert!(lowered.is_empty(), "openings {lowered:?} lowered the share");
}
