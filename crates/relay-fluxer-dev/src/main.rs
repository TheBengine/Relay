//! Developer tool. Serves a built Fluxer client and the bridge on loopback
//! with demo data shaped like one Relay server, so the client can be looked
//! at in a browser on Linux. It holds no keys and talks to no Relay server.
//!
//! Usage: `relay-fluxer-dev <built client folder> [port]`

mod messaging_demo;

use axum::body::Bytes;
use axum::extract::ws::{Message as Frame, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::http::{header, HeaderMap, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response as HttpResponse};
use axum::routing::get;
use axum::Router;
use relay_fluxer_bridge::engine::{Asked, Conn, Effect, Engine};
use relay_fluxer_bridge::ids::IdMap;
use relay_fluxer_bridge::rest::{self, Target};
use relay_fluxer_bridge::world::{self, Scope};
use relay_fluxer_bridge::{discovery, Dispatch, Request, Response};
use relay_protocol::{Bootstrap, Message};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

const TOKEN: &str = "relay-dev-token";

struct Demo {
    files: PathBuf,
    engine: Engine,
    /// Where each open gateway connection takes its frames from.
    sockets: HashMap<Conn, tokio::sync::mpsc::UnboundedSender<Frame>>,
    next_conn: Conn,
    bootstrap: Bootstrap,
    messages: Vec<Message>,
    logged: HashSet<String>,
    _ids_folder: tempfile::TempDir,
}

type Shared = Arc<Mutex<Demo>>;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0)
}

fn demo_bootstrap() -> Bootstrap {
    serde_json::from_value(json!({
        "server_name": "Relay demo",
        "server_id": "demo-server",
        "server_presentation": {"name": "Relay demo", "description": "Demo data from the bridge", "accent": 5793266},
        "user": {"id": "u-ben", "username": "benjamin", "role": "admin", "profile": {"display_name": "Benjamin"}},
        "members": [
            {"id": "u-ben", "username": "benjamin", "role": "admin", "profile": {"display_name": "Benjamin"}},
            {"id": "u-alice", "username": "alice", "role": "member", "profile": {"display_name": "Alice"}},
            {"id": "u-noah", "username": "noah", "role": "member", "profile": {"display_name": "Noah"}},
            {"id": "u-freja", "username": "freja", "role": "moderator", "profile": {"display_name": "Freja"}}
        ],
        "channels": [
            {"id": "c-general", "name": "general", "kind": "text", "topic": "Everything Relay", "position": 1},
            {"id": "c-builds", "name": "builds", "kind": "text", "topic": "", "position": 2},
            {"id": "c-news", "name": "news", "kind": "announcement", "topic": "", "position": 3},
            {"id": "c-voice", "name": "Lounge", "kind": "voice", "topic": "", "position": 4}
        ],
        "roles": [{"id": "r-mod", "name": "Moderators", "color": 3447003, "position": 5, "permissions": 0}],
        "member_roles": [{"user_id": "u-freja", "role_ids": ["r-mod"]}],
        "voice_members": []
    }))
    .expect("demo bootstrap is valid")
}

fn demo_messages() -> Vec<Message> {
    let lines = [
        (
            "u-alice",
            "2026-12-11T09:00:00Z",
            "Good morning. Is the new window up yet?",
        ),
        (
            "u-ben",
            "2026-12-11T09:01:10Z",
            "Nearly. This text comes from Relay's Rust side, shown by Fluxer's client.",
        ),
        (
            "u-noah",
            "2026-12-11T09:02:30Z",
            "So the encryption stays in Rust and the page only gets the readable text?",
        ),
        (
            "u-ben",
            "2026-12-11T09:03:05Z",
            "Yes. Keys never enter the page.",
        ),
        (
            "u-freja",
            "2026-12-11T09:05:00Z",
            "This message could not be decrypted on this PC.",
        ),
        ("u-alice", "2026-12-11T09:06:45Z", "Looks good to me."),
    ];
    lines
        .iter()
        .enumerate()
        .map(|(index, (author, time, text))| {
            serde_json::from_value(json!({
                "id": format!("m-{index}"),
                "channel_id": "c-general",
                "recipient_id": null,
                "author": {"id": author, "username": author.trim_start_matches("u-"), "role": "member",
                           "profile": {"display_name": capitalise(author.trim_start_matches("u-"))}},
                "content": text,
                "created_at": time,
                "sequence": index + 1
            }))
            .expect("demo message is valid")
        })
        .collect()
}

fn capitalise(name: &str) -> String {
    let mut letters = name.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().collect::<String>() + letters.as_str(),
        None => String::new(),
    }
}

#[tokio::main]
async fn main() {
    let mut arguments = std::env::args().skip(1);
    let Some(files) = arguments.next().map(PathBuf::from) else {
        eprintln!("usage: relay-fluxer-dev <built client folder> [port]");
        std::process::exit(2);
    };
    let port: u16 = arguments
        .next()
        .and_then(|text| text.parse().ok())
        .unwrap_or(47800);
    let app = demo_router(files);
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port))
        .await
        .expect("bind loopback");
    println!("serving on http://127.0.0.1:{port}");
    axum::serve(listener, app).await.expect("serve");
}

fn demo_router(files: PathBuf) -> Router {
    let ids_folder = tempfile::tempdir().expect("temporary folder");
    let mut engine = Engine::new(IdMap::open(ids_folder.path()).expect("id map"));
    engine.set_server(demo_bootstrap());
    let demo = Demo {
        files,
        engine,
        sockets: HashMap::new(),
        next_conn: 1,
        bootstrap: demo_bootstrap(),
        messages: demo_messages(),
        logged: HashSet::new(),
        _ids_folder: ids_folder,
    };
    Router::new()
        .route(rest::GATEWAY_PATH, get(gateway))
        .fallback(page)
        .with_state(Arc::new(Mutex::new(demo)))
}

async fn page(
    State(shared): State<Shared>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> HttpResponse {
    let host = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("127.0.0.1")
        .to_owned();
    let path = uri
        .path_and_query()
        .map(|value| value.as_str())
        .unwrap_or("/");
    match rest::classify(method.as_str(), path, &body) {
        Target::Discovery => json_reply(&Response::ok(discovery::document(
            &format!("http://{host}"),
            &format!("ws://{host}{}", rest::GATEWAY_PATH),
            &discovery::Features::stage_one(),
        ))),
        Target::Api(request) => {
            let mut demo = shared.lock().expect("demo lock");
            let response = api(&mut demo, &request);
            // Gateway events the request caused, like MESSAGE_CREATE.
            carry_out(&mut demo);
            json_reply(&response)
        }
        Target::Media(_) => StatusCode::NOT_FOUND.into_response(),
        Target::Asset(asset) => {
            let folder = shared.lock().expect("demo lock").files.clone();
            match tokio::fs::read(folder.join(&asset)).await {
                Ok(bytes) => {
                    ([(header::CONTENT_TYPE, rest::content_type(&asset))], bytes).into_response()
                }
                Err(_) => StatusCode::NOT_FOUND.into_response(),
            }
        }
        Target::Page => {
            let folder = shared.lock().expect("demo lock").files.clone();
            match tokio::fs::read_to_string(folder.join("index.html")).await {
                Ok(html) => (
                    [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
                    rest::page(&html, &format!("http://{host}"), "relay-dev"),
                )
                    .into_response(),
                Err(_) => {
                    (StatusCode::NOT_FOUND, "no index.html in the client folder").into_response()
                }
            }
        }
    }
}

fn api(demo: &mut Demo, request: &Request) -> Response {
    let now = now_ms();
    let bootstrap = demo.bootstrap.clone();
    let scope = Scope {
        server_id: &bootstrap.server_id,
        own_user_id: &bootstrap.user.id,
        now_ms: now,
    };
    // The messaging area's plans run on the demo messages and answer before
    // the stand-ins below.
    if let Some(response) = messaging_demo::answer(
        &mut demo.engine,
        &bootstrap,
        &mut demo.messages,
        request,
        now,
    ) {
        return response;
    }
    match (request.method.as_str(), request.segments().as_slice()) {
        ("POST", ["auth", "login"]) => {
            let user = demo.engine.own_user(now).unwrap_or(Value::Null);
            Response::ok(json!({"token": TOKEN, "user_id": user["id"], "user": user}))
        }
        ("GET", ["users", "@me"]) => {
            Response::ok(world::own_user(&scope, demo.engine.ids(), &bootstrap.user))
        }
        ("GET", ["channels", channel, "messages"]) => {
            let general = scope.channel_id(demo.engine.ids(), "c-general");
            let mut page: Vec<Value> = if *channel == general {
                demo.messages
                    .clone()
                    .iter()
                    .filter_map(|entry| {
                        world::message(&scope, demo.engine.ids(), entry, &entry.content)
                    })
                    .collect()
            } else {
                Vec::new()
            };
            // The client expects the newest message first.
            page.reverse();
            Response::ok(Value::Array(page))
        }
        _ => {
            let shape = rest::route_shape(request);
            if demo.logged.insert(shape.clone()) {
                println!("no route: {shape}");
            }
            rest::unknown_route(request)
        }
    }
}

async fn gateway(State(shared): State<Shared>, upgrade: WebSocketUpgrade) -> HttpResponse {
    upgrade.on_upgrade(move |socket| serve_gateway(socket, shared))
}

async fn serve_gateway(mut socket: WebSocket, shared: Shared) {
    let (sender, mut frames) = tokio::sync::mpsc::unbounded_channel();
    let conn = {
        let mut demo = shared.lock().expect("demo lock");
        let conn = demo.next_conn;
        demo.next_conn += 1;
        demo.sockets.insert(conn, sender);
        if demo.engine.open(conn).is_err() {
            return;
        }
        carry_out(&mut demo);
        conn
    };
    loop {
        tokio::select! {
            outgoing = frames.recv() => {
                let Some(frame) = outgoing else { break };
                let closing = matches!(frame, Frame::Close(_));
                if socket.send(frame).await.is_err() || closing {
                    break;
                }
            }
            incoming = socket.recv() => {
                let Some(Ok(frame)) = incoming else { break };
                let mut demo = shared.lock().expect("demo lock");
                let online = |_: &str, user: &str| user != "u-noah";
                let asked = match frame {
                    Frame::Text(text) => demo.engine.text(conn, text.as_str(), now_ms(), &online),
                    Frame::Binary(bytes) => demo.engine.binary(conn, &bytes, now_ms(), &online),
                    Frame::Close(_) => break,
                    Frame::Ping(_) | Frame::Pong(_) => Vec::new(),
                };
                for ask in asked {
                    answer(&mut demo, ask);
                }
                carry_out(&mut demo);
            }
        }
    }
    let mut demo = shared.lock().expect("demo lock");
    demo.engine.closed(conn);
    demo.sockets.remove(&conn);
}

/// What the real window hands to the areas.
fn answer(demo: &mut Demo, ask: Asked) {
    match ask {
        Asked::Identify { conn, token } => {
            if token != TOKEN {
                demo.engine.reject(conn);
                return;
            }
            let session = format!("relay-dev-{}", now_ms());
            match demo.engine.build_ready(&session, now_ms()) {
                Some(ready) => demo.engine.ready(conn, ready),
                None => demo.engine.reject(conn),
            }
        }
        Asked::GuildSync { conn, guild, .. } => demo.engine.dispatch_to(
            conn,
            &Dispatch {
                event: "GUILD_SYNC",
                data: guild,
            },
        ),
        // The demo has no saved servers, so nothing is ever a placeholder.
        Asked::Load { .. } => {}
        Asked::Op { op, .. } => {
            if demo.logged.insert(format!("op {op}")) {
                println!("no handler: gateway op {op}");
            }
        }
    }
}

fn carry_out(demo: &mut Demo) {
    for effect in demo.engine.take_effects() {
        match effect {
            Effect::Frame { conn, text } => {
                if let Some(socket) = demo.sockets.get(&conn) {
                    let _ = socket.send(Frame::Text(text.into()));
                }
            }
            Effect::Close { conn, code, reason } => {
                if let Some(socket) = demo.sockets.remove(&conn) {
                    let _ = socket.send(Frame::Close(Some(axum::extract::ws::CloseFrame {
                        code,
                        reason: reason.into(),
                    })));
                }
            }
            // The demo answers every request at once.
            Effect::Answer { .. } => {}
        }
    }
}

fn json_reply(response: &Response) -> HttpResponse {
    let status = StatusCode::from_u16(response.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    if response.body.is_null() {
        return status.into_response();
    }
    (
        status,
        [(header::CONTENT_TYPE, "application/json")],
        response.body.to_string(),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::{SinkExt, StreamExt};
    use hyper_util::{rt::TokioIo, service::TowerToHyperService};
    use tokio_tungstenite::{client_async, tungstenite::Message};

    // Exercise the HTTP upgrade and real WebSocket framing without a port,
    // a built UI, an installed Relay profile or an external server.
    #[tokio::test]
    async fn gateway_replies_to_paged_subscriptions() {
        tokio::time::timeout(std::time::Duration::from_secs(5), exchange())
            .await
            .expect("gateway timed out");
    }

    async fn exchange() {
        let (client, server) = tokio::io::duplex(8192);
        let service = TowerToHyperService::new(demo_router(PathBuf::new()));
        tokio::spawn(async move {
            hyper::server::conn::http1::Builder::new()
                .serve_connection(TokioIo::new(server), service)
                .with_upgrades()
                .await
                .unwrap();
        });
        let (mut socket, _) = client_async("ws://localhost/gateway", client)
            .await
            .unwrap();
        let decode = |msg: Message| serde_json::from_str::<Value>(msg.to_text().unwrap()).unwrap();
        let hello = decode(socket.next().await.unwrap().unwrap());
        assert_eq!(hello["op"], 10);
        let identify = json!({"op":2,"d":{"token":TOKEN}});
        socket
            .send(Message::text(identify.to_string()))
            .await
            .unwrap();
        let ready = decode(socket.next().await.unwrap().unwrap());
        assert_eq!(ready["t"], "READY");
        let guild = &ready["d"]["guilds"][0];
        let id = guild["id"].as_str().unwrap();
        let channel = guild["channels"][0]["id"].as_str().unwrap();
        let subscribe = json!({"op":14,"d":{"subscriptions":{id:{
            "member_list_channels":{channel:[[0,1],[2,99]]}
        }}}});
        socket
            .send(Message::text(subscribe.to_string()))
            .await
            .unwrap();
        for (sequence, length) in [(2, 2), (3, 4)] {
            let frame = decode(socket.next().await.unwrap().unwrap());
            assert_eq!(frame["t"], "GUILD_MEMBER_LIST_UPDATE");
            assert_eq!(frame["s"], sequence);
            assert_eq!(frame["d"]["channel_id"], channel);
            assert_eq!(
                frame["d"]["ops"][0]["items"].as_array().unwrap().len(),
                length
            );
        }
        socket
            .send(Message::text(r#"{"op":1,"d":3}"#))
            .await
            .unwrap();
        assert_eq!(
            decode(socket.next().await.unwrap().unwrap()),
            json!({"op":11})
        );
        socket.close(None).await.unwrap();
    }
}
