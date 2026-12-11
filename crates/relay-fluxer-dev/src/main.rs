//! Developer tool. Serves a built Fluxer client and the bridge on loopback
//! with demo data shaped like one Relay server, so the client can be looked
//! at in a browser on Linux. It holds no keys and talks to no Relay server.
//!
//! Usage: `relay-fluxer-dev <built client folder> [port]`

use axum::body::Bytes;
use axum::extract::ws::{Message as Frame, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::http::{header, HeaderMap, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response as HttpResponse};
use axum::routing::get;
use axum::Router;
use relay_fluxer_bridge::gateway::{Out, Session, OP_LAZY_REQUEST};
use relay_fluxer_bridge::ids::IdMap;
use relay_fluxer_bridge::rest::{self, Target};
use relay_fluxer_bridge::world::{self, Scope};
use relay_fluxer_bridge::{discovery, lazy, Request, Response};
use relay_protocol::{Bootstrap, Message};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

const TOKEN: &str = "relay-dev-token";

struct Demo {
    files: PathBuf,
    ids: IdMap,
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
    let ids_folder = tempfile::tempdir().expect("temporary folder");
    let demo = Demo {
        files,
        ids: IdMap::open(ids_folder.path()).expect("id map"),
        bootstrap: demo_bootstrap(),
        messages: demo_messages(),
        logged: HashSet::new(),
        _ids_folder: ids_folder,
    };
    let app = Router::new()
        .route(rest::GATEWAY_PATH, get(gateway))
        .fallback(page)
        .with_state(Arc::new(Mutex::new(demo)));
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port))
        .await
        .expect("bind loopback");
    println!("serving on http://127.0.0.1:{port}");
    axum::serve(listener, app).await.expect("serve");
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
            json_reply(&api(&mut demo, &request))
        }
        Target::Media(_) => StatusCode::NOT_FOUND.into_response(),
        Target::Asset(asset) => {
            let folder = shared.lock().expect("demo lock").files.clone();
            match tokio::fs::read(folder.join(&asset)).await {
                Ok(bytes) => ([(header::CONTENT_TYPE, mime(&asset))], bytes).into_response(),
                Err(_) => StatusCode::NOT_FOUND.into_response(),
            }
        }
        Target::Page => {
            let folder = shared.lock().expect("demo lock").files.clone();
            match tokio::fs::read_to_string(folder.join("index.html")).await {
                Ok(html) => (
                    [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
                    html.replace("{{CSP_NONCE_PLACEHOLDER}}", "relay-dev"),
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
    match (request.method.as_str(), request.segments().as_slice()) {
        ("POST", ["auth", "login"]) => {
            let user = world::own_user(&scope, &mut demo.ids, &bootstrap.user);
            Response::ok(json!({"token": TOKEN, "user_id": user["id"], "user": user}))
        }
        ("GET", ["users", "@me"]) => {
            Response::ok(world::own_user(&scope, &mut demo.ids, &bootstrap.user))
        }
        ("GET", ["channels", channel, "messages"]) => {
            let general = scope.channel_id(&mut demo.ids, "c-general");
            let mut page: Vec<Value> = if *channel == general {
                demo.messages
                    .clone()
                    .iter()
                    .filter_map(|entry| {
                        world::message(&scope, &mut demo.ids, entry, &entry.content)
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
    let (mut session, hello) = Session::open();
    let mut inflate = Inflate::new();
    let mut pending = vec![hello];
    loop {
        for out in std::mem::take(&mut pending) {
            match out {
                Out::Text(text) => {
                    println!(
                        "gateway out: {}",
                        text.chars().take(160).collect::<String>()
                    );
                    if socket.send(Frame::Text(text.into())).await.is_err() {
                        return;
                    }
                }
                Out::Close { code, reason } => {
                    let _ = socket
                        .send(Frame::Close(Some(axum::extract::ws::CloseFrame {
                            code,
                            reason: reason.into(),
                        })))
                        .await;
                    return;
                }
                Out::Identify { token, .. } => {
                    if token != TOKEN {
                        pending.extend(session.reject());
                        continue;
                    }
                    let ready = {
                        let mut demo = shared.lock().expect("demo lock");
                        let bootstrap = demo.bootstrap.clone();
                        let scope = Scope {
                            server_id: &bootstrap.server_id,
                            own_user_id: &bootstrap.user.id,
                            now_ms: now_ms(),
                        };
                        let own = world::own_user(&scope, &mut demo.ids, &bootstrap.user);
                        let guild = world::guild(&scope, &mut demo.ids, &bootstrap);
                        world::ready(&format!("relay-dev-{}", now_ms()), own, vec![guild])
                    };
                    pending.extend(session.ready(ready));
                }
                Out::Op { op, data } => {
                    if op != OP_LAZY_REQUEST {
                        continue;
                    }
                    let dispatches = {
                        let mut demo = shared.lock().expect("demo lock");
                        let bootstrap = demo.bootstrap.clone();
                        lazy::answer(
                            &data,
                            &mut demo.ids,
                            now_ms(),
                            &|id| {
                                (id == bootstrap.server_id)
                                    .then_some((bootstrap.server_id.as_str(), &bootstrap))
                            },
                            &|_, user| user != "u-noah",
                        )
                    };
                    for dispatch in &dispatches {
                        pending.extend(session.dispatch(dispatch));
                    }
                }
            }
        }
        if !pending.is_empty() {
            continue;
        }
        let frame = match socket.recv().await {
            Some(Ok(frame)) => frame,
            other => {
                println!(
                    "gateway: socket ended: {:?}",
                    other.map(|result| result.map(|_| ()).map_err(|error| error.to_string()))
                );
                return;
            }
        };
        match frame {
            Frame::Text(text) => pending.extend(session.on_frame(text.as_str())),
            Frame::Binary(bytes) => match inflate.feed(&bytes) {
                Ok(text) if text.is_empty() => {
                    println!(
                        "gateway in: {} compressed bytes gave no text yet",
                        bytes.len()
                    );
                }
                Ok(text) => {
                    println!("gateway in: {}", text.chars().take(160).collect::<String>());
                    pending.extend(session.on_frame(&text))
                }
                Err(error) => {
                    println!("gateway: cannot decode a client frame: {error}");
                    pending.extend(session.server_lost());
                }
            },
            Frame::Close(_) => return,
            Frame::Ping(_) | Frame::Pong(_) => {}
        }
    }
}

/// The client compresses every frame as one flushed block of a single zstd
/// stream per connection.
struct Inflate {
    decoder: zstd::stream::raw::Decoder<'static>,
}

impl Inflate {
    fn new() -> Self {
        Self {
            decoder: zstd::stream::raw::Decoder::new().expect("zstd decoder"),
        }
    }

    fn feed(&mut self, bytes: &[u8]) -> Result<String, String> {
        use zstd::stream::raw::{InBuffer, Operation, OutBuffer};
        let mut input = InBuffer::around(bytes);
        let mut text = Vec::new();
        let mut chunk = vec![0u8; 64 * 1024];
        loop {
            let mut output = OutBuffer::around(&mut chunk[..]);
            self.decoder
                .run(&mut input, &mut output)
                .map_err(|error| error.to_string())?;
            let written = output.pos();
            text.extend_from_slice(&chunk[..written]);
            if input.pos() >= bytes.len() && written < chunk.len() {
                break;
            }
            if text.len() > 8 * 1024 * 1024 {
                return Err("frame is larger than 8 MiB".into());
            }
        }
        String::from_utf8(text).map_err(|error| error.to_string())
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

fn mime(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json",
        "wasm" => "application/wasm",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "ttf" => "font/ttf",
        "mp3" => "audio/mpeg",
        "ogg" => "audio/ogg",
        "txt" => "text/plain; charset=utf-8",
        "xml" => "application/xml",
        _ => "application/octet-stream",
    }
}
