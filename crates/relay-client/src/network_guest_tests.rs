use super::*;

const SERVER_ID: &str = "4be44aef-8c98-4db6-a9d5-81c2eb311330";

fn guest_user() -> User {
    User {
        id: "guest-user".into(),
        username: "visitor-1234".into(),
        role: relay_protocol::GUEST_ROLE.into(),
        ..Default::default()
    }
}

fn guest_server(refuse: bool) -> MockHttp {
    MockHttp::with_request(move |request| match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/api/health") => Reply::json(
            200,
            json!({"ok":true,"server_name":"Fixture","server_id":SERVER_ID,
                "protocol_version":relay_protocol::API_PROTOCOL_VERSION,"rtc_enabled":false,
                "guest_join":true}),
        ),
        ("POST", "/api/guest") if refuse => Reply::json(
            403,
            json!({"error":"This server requires an account.","code":"guests_off"}),
        ),
        ("POST", "/api/guest") => Reply::json(
            200,
            serde_json::to_value(Session { token: "guest-token".into(), user: guest_user() })
                .unwrap(),
        ),
        ("GET", "/api/bootstrap") => Reply::json(
            200,
            serde_json::to_value(Bootstrap {
                user: guest_user(),
                server_id: SERVER_ID.into(),
                protection: CommunityProtection {
                    level: ProtectionLevel::Open,
                    revision: 1,
                    ..Default::default()
                },
                ..Default::default()
            })
            .unwrap(),
        ),
        ("PUT", "/api/settings/guests") => {
            let body: serde_json::Value = serde_json::from_slice(&request.body).unwrap();
            Reply::json(200, body)
        }
        ("GET", "/api/settings/guests") => Reply::json(200, json!({"enabled":true})),
        ("POST", "/api/guest/keep") => {
            let mut user = guest_user();
            user.role = "member".into();
            user.username = "visitor".into();
            Reply::json(200, serde_json::to_value(user).unwrap())
        }
        _ => Reply::json(404, json!({"error":"not part of the guest fixture"})),
    })
}

fn join(url: &str) -> Command {
    Command::GuestJoin {
        authority: None,
        url: url.into(),
        expected_server_id: Some(SERVER_ID.into()),
        name: "  Visitor ".into(),
        invite: "fixture-invite".into(),
        request_id: 41,
    }
}

#[test]
fn a_guest_join_posts_only_the_name_and_invitation_and_connects() {
    let server = guest_server(false);
    let mut test = TestWorker::new();
    test.worker.command(join(&server.url));
    let updates = test.drain();
    assert!(
        updates.iter().any(|u| matches!(u, Update::Connected { session, .. } if session.user.role == "guest")),
        "{} updates", updates.len()
    );
    let requests = server.requests.lock().unwrap();
    let posted = requests.iter().find(|r| r.path == "/api/guest").expect("guest request");
    let body: serde_json::Value = serde_json::from_slice(&posted.body).unwrap();
    assert_eq!(body, json!({"name":"Visitor","invite":"fixture-invite"}));
    assert!(posted.authorization.is_none());
}

#[test]
fn a_refused_guest_join_reports_the_servers_reason() {
    let server = guest_server(true);
    let mut test = TestWorker::new();
    test.worker.command(join(&server.url));
    assert!(test.drain().iter().any(|u| matches!(
        u,
        Update::RequestFailed { request_id: 41, error } if error == "This server requires an account."
    )));
}

#[test]
fn a_bad_name_never_reaches_the_server() {
    let server = guest_server(false);
    let mut test = TestWorker::new();
    let Command::GuestJoin { authority, url, expected_server_id, invite, request_id, .. } = join(&server.url) else {
        unreachable!()
    };
    test.worker.command(Command::GuestJoin {
        authority,
        url,
        expected_server_id,
        name: "x".into(),
        invite,
        request_id,
    });
    assert!(test.drain().iter().any(|u| matches!(u, Update::RequestFailed { request_id: 41, .. })));
    assert!(!server.requests.lock().unwrap().iter().any(|r| r.path == "/api/guest"));
}

#[test]
fn the_owner_reads_and_sets_the_guest_switch() {
    let server = guest_server(false);
    let mut test = TestWorker::new();
    test.connection(server.url.clone());
    let origin = test.command_origin();
    let updates = test.handle(Command::GuestAccess { origin: origin.clone(), set: None });
    assert!(updates.iter().any(|u| matches!(u, Update::GuestAccess { enabled: true, .. })));
    let updates = test.handle(Command::GuestAccess { origin, set: Some(false) });
    assert!(updates.iter().any(|u| matches!(u, Update::GuestAccess { enabled: false, .. })));
    let requests = server.requests.lock().unwrap();
    let put = requests.iter().find(|r| r.method == "PUT").unwrap();
    assert_eq!(put.path, "/api/settings/guests");
    assert_eq!(serde_json::from_slice::<serde_json::Value>(&put.body).unwrap(), json!({"enabled":false}));
}

#[test]
fn keeping_a_place_reports_the_new_account() {
    let server = guest_server(false);
    let mut test = TestWorker::new();
    test.connection(server.url.clone());
    let origin = test.command_origin();
    let updates = test.handle(Command::GuestKeep {
        origin,
        username: "visitor".into(),
        password: "a-long-test-password".into(),
    });
    assert!(updates.iter().any(|u| matches!(u, Update::GuestKept { user, .. } if user.role == "member" && user.username == "visitor")));
    let requests = server.requests.lock().unwrap();
    let keep = requests.iter().find(|r| r.path == "/api/guest/keep").unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&keep.body).unwrap(),
        json!({"username":"visitor","password":"a-long-test-password"})
    );
}
