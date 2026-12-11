//! The entry point of `relay-web`: the window that shows Fluxer's client on
//! top of Relay's core.
//!
//! The page runs as a plain web page on one origin that serves the installed
//! client files, the discovery document, the API and media. Nothing is loaded
//! from the network, and keys and Relay sessions never enter the page.

#[cfg(feature = "web-ui-loopback")]
use crate::fluxer_bridge::{self, Host};
use crate::fluxer_bridge::{HostEvent, Start};
use std::path::PathBuf;
use std::sync::mpsc;

// The window that reads `client` without the loopback host lands next.
#[cfg_attr(not(feature = "web-ui-loopback"), allow(dead_code))]
struct Options {
    /// The folder with the built client (`index.html`, `assets/`).
    client: PathBuf,
    /// Serve on this loopback port for a browser. Developer builds only.
    loopback: Option<u16>,
}

fn options() -> Result<Options, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |name: &str| {
        args.iter()
            .position(|arg| arg == name)
            .and_then(|index| args.get(index + 1))
            .cloned()
    };
    let client = value("--client")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("RELAY_WEB_CLIENT").map(PathBuf::from))
        .or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(|folder| folder.join("web")))
        })
        .ok_or("Relay could not find its interface files.")?;
    if !client.join("index.html").is_file() {
        return Err(format!(
            "Relay's interface files are missing: no index.html in {}",
            client.display()
        ));
    }
    let loopback = match value("--loopback") {
        Some(port) => Some(
            port.parse::<u16>()
                .map_err(|_| "--loopback needs a port number".to_owned())?,
        ),
        None => None,
    };
    Ok(Options { client, loopback })
}

fn config_dir() -> PathBuf {
    std::env::var_os("RELAY_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(|| {
            directories::ProjectDirs::from("org", "Relay", "Relay")
                .map(|dirs| dirs.config_dir().to_path_buf())
        })
        .unwrap_or_else(|| PathBuf::from("data"))
}

/// The session to open first: the one the egui app would resume.
fn start(config: &std::path::Path) -> Start {
    // Smoke runs supply credentials through the environment, like the egui
    // app. The password is never saved.
    if let (Ok(url), Ok(username), Ok(password)) = (
        std::env::var("RELAY_TEST_SERVER"),
        std::env::var("RELAY_TEST_USERNAME"),
        std::env::var("RELAY_TEST_PASSWORD"),
    ) {
        return Start::Password {
            url,
            username,
            password,
        };
    }
    let Some(preferences) = std::fs::read(config.join("preferences.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
    else {
        return Start::Nothing;
    };
    let Some(url) = preferences
        .get("server")
        .and_then(|value| value.as_str())
        .filter(|url| !url.is_empty())
    else {
        return Start::Nothing;
    };
    let saved = preferences
        .get("communities")
        .and_then(|value| value.as_array())
        .and_then(|list| {
            list.iter()
                .find(|entry| entry.get("url").and_then(|value| value.as_str()) == Some(url))
        });
    match saved {
        Some(entry) => Start::Resume {
            url: url.to_owned(),
            expected_server_id: entry
                .get("server_id")
                .and_then(|value| value.as_str())
                .filter(|id| !id.is_empty())
                .map(str::to_owned),
        },
        None => Start::Nothing,
    }
}

pub(crate) fn run() -> i32 {
    let options = match options() {
        Ok(options) => options,
        Err(error) => {
            eprintln!("{error}");
            return 2;
        }
    };
    let config = config_dir();
    if let Err(error) = std::fs::create_dir_all(&config) {
        eprintln!("Relay cannot use its data folder: {error}");
        return 2;
    }
    let (events, inbox) = mpsc::channel::<HostEvent>();
    let wake = {
        let events = std::sync::Mutex::new(events.clone());
        move || {
            if let Ok(events) = events.lock() {
                let _ = events.send(HostEvent::Wake);
            }
        }
    };
    let start = start(&config);
    match options.loopback {
        #[cfg(feature = "web-ui-loopback")]
        Some(port) => {
            let origin = format!("http://127.0.0.1:{port}");
            let host = Host {
                gateway: format!("ws://127.0.0.1:{port}/gateway"),
                origin: origin.clone(),
                // A browser tab has no host channel; Relay-only screens need
                // the real window.
                deliver: Box::new(|_| {}),
            };
            let server = std::thread::spawn({
                let client = options.client.clone();
                move || loopback::serve(port, client, events)
            });
            let result = fluxer_bridge::run(inbox, wake, host, &config, start);
            drop(server);
            match result {
                Ok(()) => 0,
                Err(error) => {
                    eprintln!("{error}");
                    1
                }
            }
        }
        #[cfg(not(feature = "web-ui-loopback"))]
        Some(_) => {
            eprintln!("This build of Relay cannot serve its interface to a browser.");
            2
        }
        None => {
            // The WebView2 window is the next step of the new interface. Until
            // it lands, this binary only runs with --loopback in developer
            // builds.
            let _ = (inbox, wake, start, config);
            eprintln!("The Relay window for the new interface is not built yet.");
            2
        }
    }
}

#[cfg(feature = "web-ui-loopback")]
mod loopback {
    //! Developer only. The same origin the window serves, on 127.0.0.1, so a
    //! browser can show the new interface on a system without WebView2.

    use crate::fluxer_bridge::{HostEvent, HttpReply, WsOut};
    use axum::body::Bytes;
    use axum::extract::ws::{CloseFrame, Message as Frame, WebSocket, WebSocketUpgrade};
    use axum::extract::State;
    use axum::http::{header, HeaderMap, Method, StatusCode, Uri};
    use axum::response::{IntoResponse, Response as HttpResponse};
    use axum::routing::get;
    use axum::Router;
    use relay_fluxer_bridge::rest;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{mpsc, Arc, Mutex};

    struct Shared {
        client: PathBuf,
        events: Mutex<mpsc::Sender<HostEvent>>,
        next_conn: AtomicU64,
        /// The only `Host` and `Origin` this server answers. It refuses pages
        /// of other sites that point a browser at the port.
        authority: String,
    }

    impl Shared {
        fn send(&self, event: HostEvent) -> bool {
            self.events
                .lock()
                .map(|events| events.send(event).is_ok())
                .unwrap_or(false)
        }

        fn allowed(&self, headers: &HeaderMap) -> bool {
            let host = headers
                .get(header::HOST)
                .and_then(|value| value.to_str().ok());
            let origin = headers
                .get(header::ORIGIN)
                .and_then(|value| value.to_str().ok());
            host == Some(self.authority.as_str())
                && origin.is_none_or(|origin| origin == format!("http://{}", self.authority))
        }
    }

    pub(super) fn serve(port: u16, client: PathBuf, events: mpsc::Sender<HostEvent>) {
        let shared = Arc::new(Shared {
            client,
            events: Mutex::new(events),
            next_conn: AtomicU64::new(1),
            authority: format!("127.0.0.1:{port}"),
        });
        let runtime = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(runtime) => runtime,
            Err(error) => {
                eprintln!("relay-web: cannot start the loopback server: {error}");
                return;
            }
        };
        runtime.block_on(async move {
            let app = Router::new()
                .route(rest::GATEWAY_PATH, get(gateway))
                .fallback(page)
                .with_state(shared.clone());
            let listener = match tokio::net::TcpListener::bind(("127.0.0.1", port)).await {
                Ok(listener) => listener,
                Err(error) => {
                    eprintln!("relay-web: cannot listen on 127.0.0.1:{port}: {error}");
                    shared.send(HostEvent::Quit);
                    return;
                }
            };
            println!("relay-web: serving on http://127.0.0.1:{port}");
            if let Err(error) = axum::serve(listener, app).await {
                eprintln!("relay-web: the loopback server stopped: {error}");
            }
            shared.send(HostEvent::Quit);
        });
    }

    async fn page(
        State(shared): State<Arc<Shared>>,
        method: Method,
        uri: Uri,
        headers: HeaderMap,
        body: Bytes,
    ) -> HttpResponse {
        if !shared.allowed(&headers) {
            return StatusCode::FORBIDDEN.into_response();
        }
        let (reply, answer) = tokio::sync::oneshot::channel();
        let sent = shared.send(HostEvent::Http {
            method: method.as_str().to_owned(),
            path_and_query: uri
                .path_and_query()
                .map(|value| value.as_str())
                .unwrap_or("/")
                .to_owned(),
            body: body.to_vec(),
            reply: Box::new(move |reply_value| {
                let _ = reply.send(reply_value);
            }),
        });
        if !sent {
            return StatusCode::SERVICE_UNAVAILABLE.into_response();
        }
        match answer.await {
            Ok(HttpReply::File(path)) => match tokio::fs::read(shared.client.join(&path)).await {
                Ok(bytes) => {
                    ([(header::CONTENT_TYPE, rest::content_type(&path))], bytes).into_response()
                }
                Err(_) => StatusCode::NOT_FOUND.into_response(),
            },
            Ok(HttpReply::Page) => {
                match tokio::fs::read_to_string(shared.client.join("index.html")).await {
                    Ok(html) => (
                        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
                        html.replace("{{CSP_NONCE_PLACEHOLDER}}", "relay"),
                    )
                        .into_response(),
                    Err(_) => StatusCode::NOT_FOUND.into_response(),
                }
            }
            Ok(HttpReply::Json(response)) => {
                let status = StatusCode::from_u16(response.status)
                    .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
                if response.body.is_null() {
                    status.into_response()
                } else {
                    (
                        status,
                        [(header::CONTENT_TYPE, "application/json")],
                        response.body.to_string(),
                    )
                        .into_response()
                }
            }
            Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
        }
    }

    async fn gateway(
        State(shared): State<Arc<Shared>>,
        headers: HeaderMap,
        upgrade: WebSocketUpgrade,
    ) -> HttpResponse {
        if !shared.allowed(&headers) {
            return StatusCode::FORBIDDEN.into_response();
        }
        upgrade.on_upgrade(move |socket| serve_gateway(socket, shared))
    }

    async fn serve_gateway(mut socket: WebSocket, shared: Arc<Shared>) {
        let conn = shared.next_conn.fetch_add(1, Ordering::Relaxed);
        let (sender, mut outgoing) = tokio::sync::mpsc::unbounded_channel::<WsOut>();
        let opened = shared.send(HostEvent::WsOpen {
            conn,
            sink: Box::new(move |out| {
                let _ = sender.send(out);
            }),
        });
        if !opened {
            return;
        }
        loop {
            tokio::select! {
                out = outgoing.recv() => match out {
                    Some(WsOut::Text(text)) => {
                        if socket.send(Frame::Text(text.into())).await.is_err() {
                            break;
                        }
                    }
                    Some(WsOut::Close { code, reason }) => {
                        let _ = socket
                            .send(Frame::Close(Some(CloseFrame { code, reason: reason.into() })))
                            .await;
                        break;
                    }
                    None => break,
                },
                incoming = socket.recv() => match incoming {
                    Some(Ok(Frame::Text(text))) => {
                        shared.send(HostEvent::WsText { conn, text: text.as_str().to_owned() });
                    }
                    Some(Ok(Frame::Binary(bytes))) => {
                        shared.send(HostEvent::WsBinary { conn, bytes: bytes.to_vec() });
                    }
                    Some(Ok(Frame::Ping(_) | Frame::Pong(_))) => {}
                    Some(Ok(Frame::Close(_))) | Some(Err(_)) | None => break,
                },
            }
        }
        shared.send(HostEvent::WsClosed { conn });
    }
}
