//! Optional app-wide OIDC account. Community logins and chat keys are independent.
//! Credentials remain in the identity page; remembered refresh tokens use the OS vault.
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use eframe::egui;
use openidconnect::{
    core::{
        CoreAuthenticationFlow, CoreClient, CoreIdTokenVerifier, CoreJwsSigningAlgorithm,
        CoreProviderMetadata, CoreTokenResponse,
    },
    AccessTokenHash, AuthorizationCode, ClientId, CsrfToken, EndpointMaybeSet, EndpointNotSet,
    EndpointSet, HttpRequest, HttpResponse, IssuerUrl, Nonce, OAuth2TokenResponse,
    PkceCodeChallenge, RedirectUrl, Scope, SyncHttpClient, TokenResponse,
};
use std::{
    collections::HashMap,
    io::{self, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc, Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use subtle::ConstantTimeEq;
use url::Url;
use zeroize::Zeroizing;

const CALLBACK_PATH: &str = "/relay-account/callback";
const CALLBACK_PORT: u16 = 4583;
// The in-app form can be waiting before the user begins typing, and enrollment
// or a second factor needs time. Cancellation still stops the listener promptly.
const SIGNIN_TIMEOUT: Duration = Duration::from_secs(600);
const RESPONSE_LIMIT: u64 = 256 * 1024;
static WORKERS: AtomicUsize = AtomicUsize::new(0);

type Result<T> = std::result::Result<T, &'static str>;

#[derive(Clone, PartialEq, Eq)]
pub struct Provider {
    issuer: Url,
    client_id: String,
    #[cfg(test)]
    fixture_http: bool,
}

impl Provider {
    /// The configured issuer, for the public discovery check. Not a secret.
    pub fn issuer_url(&self) -> &Url {
        &self.issuer
    }

    pub fn configured() -> Result<Option<Self>> {
        let issuer = std::env::var("RELAY_ACCOUNT_ISSUER")
            .ok()
            .or_else(|| option_env!("RELAY_ACCOUNT_ISSUER").map(str::to_owned));
        let Some(issuer) = issuer.filter(|value| !value.trim().is_empty()) else {
            return Ok(None);
        };
        let client = std::env::var("RELAY_ACCOUNT_CLIENT_ID")
            .ok()
            .or_else(|| option_env!("RELAY_ACCOUNT_CLIENT_ID").map(str::to_owned))
            .unwrap_or_else(|| "relay-desktop".into());
        Self::new(&issuer, &client).map(Some)
    }

    pub fn new(issuer: &str, client_id: &str) -> Result<Self> {
        let issuer = Url::parse(issuer.trim().trim_end_matches('/'))
            .map_err(|_| "The Relay account service address is invalid.")?;
        if (issuer.scheme() != "https" && !qa_loopback(&issuer))
            || !plain_url(&issuer)
            || issuer.host_str().is_none()
            || issuer.path() == "/"
            || client_id.is_empty()
            || client_id.len() > 128
            || client_id
                .chars()
                .any(|c| c.is_control() || c.is_whitespace())
        {
            return Err(
                "Relay accounts require a configured HTTPS identity service and public client ID.",
            );
        }
        Ok(Self {
            issuer,
            client_id: client_id.into(),
            #[cfg(test)]
            fixture_http: false,
        })
    }

    /// One independently hosted Friends service beside the account provider.
    /// The address is explicit; never adopt a service supplied by a community.
    pub fn people_url(&self) -> Result<String> {
        #[cfg(test)]
        if self.fixture_http {
            // Explicit owned-loopback fixtures never contact a configured
            // production Friends service, including inherited environment.
            assert_eq!(self.issuer.scheme(), "http");
            assert_eq!(self.issuer.host_str(), Some("127.0.0.1"));
            assert!(self.issuer.port().is_some());
            return Ok(format!("{}/people", self.issuer.origin().ascii_serialization()));
        }
        let configured = std::env::var("RELAY_PEOPLE_URL")
            .ok()
            .or_else(|| option_env!("RELAY_PEOPLE_URL").map(str::to_owned));
        let url = configured
            .unwrap_or_else(|| format!("{}/people", self.issuer.origin().ascii_serialization()));
        people_destination(&url)
    }

    pub fn service(&self) -> &str {
        self.issuer.host_str().unwrap_or("Relay account service")
    }
    pub fn management_url(&self) -> String {
        format!("{}/account/", self.issuer.as_str().trim_end_matches('/'))
    }
    pub fn configure_host(&self, command: &mut std::process::Command) {
        command
            .env("RELAY_ACCOUNT_ISSUER", self.issuer.as_str())
            .env("RELAY_ACCOUNT_CLIENT_ID", &self.client_id);
    }

    pub fn matches(&self, service: &relay_protocol::AccountProvider) -> bool {
        self.issuer.as_str() == service.issuer && self.client_id == service.client_id
    }

    #[cfg(all(test, any(windows, feature = "web-ui-loopback")))]
    pub(crate) fn owned_loopback_fixture(issuer: &str) -> Self {
        let issuer = Url::parse(issuer).expect("own fixture issuer");
        assert_eq!(issuer.scheme(), "http");
        assert_eq!(issuer.host_str(), Some("127.0.0.1"));
        assert_eq!(issuer.path(), "/realms/relay-accounts");
        assert!(issuer.port().is_some() && plain_url(&issuer));
        Self {
            issuer,
            client_id: "relay-desktop".into(),
            fixture_http: true,
        }
    }

    fn allows(&self, url: &Url) -> bool {
        let secure = url.scheme() == "https" || qa_loopback(url);
        #[cfg(test)]
        let secure = secure
            || (self.fixture_http && url.scheme() == "http" && url.host_str() == Some("127.0.0.1"));
        secure && plain_url(url) && url.origin() == self.issuer.origin()
    }
}

fn people_destination(url: &str) -> Result<String> {
    let parsed = Url::parse(url).map_err(|_| "The Friends service address is invalid.")?;
    if (parsed.scheme() != "https" && !qa_loopback(&parsed))
        || !plain_url(&parsed)
        || parsed.host_str().is_none()
    {
        return Err("Friends require a configured HTTPS service.");
    }
    Ok(parsed.as_str().trim_end_matches('/').into())
}

/// QA builds only (`qa-loopback-identity`): an owned loopback identity service
/// on 127.0.0.1 with an explicit port may use plain HTTP. Never in a release.
pub(crate) fn qa_loopback(url: &Url) -> bool {
    cfg!(feature = "qa-loopback-identity")
        && url.scheme() == "http"
        && url.host_str() == Some("127.0.0.1")
        && url.port().is_some()
}

fn plain_url(url: &Url) -> bool {
    url.as_str().len() <= 4096
        && url.username().is_empty()
        && url.password().is_none()
        && url.fragment().is_none()
        && url.query().is_none()
}

#[derive(Clone)]
pub struct Account {
    pub issuer: String,
    pub subject: String,
    pub handle: String,
    pub expires_at: u64,
}

fn handle_valid(handle: &str) -> bool {
    (3..=24).contains(&handle.len())
        && handle.as_bytes()[0].is_ascii_alphabetic()
        && handle
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

struct Transport {
    client: reqwest::blocking::Client,
    provider: Provider,
    cancelled: Arc<AtomicBool>,
}

impl SyncHttpClient for Transport {
    type Error = io::Error;
    fn call(&self, request: HttpRequest) -> io::Result<HttpResponse> {
        let fail = || io::Error::other("Relay account request failed");
        let url = Url::parse(&request.uri().to_string()).map_err(|_| fail())?;
        if self.cancelled.load(Ordering::Acquire)
            || !self.provider.allows(&url)
            || request.body().len() > 16 * 1024
        {
            return Err(fail());
        }
        #[cfg(test)]
        if self.provider.fixture_http {
            if let Some(response) = tests::fixture_response(&self.provider, &request) {
                return Ok(response);
            }
        }
        let (parts, body) = request.into_parts();
        let send = |client: &reqwest::blocking::Client| {
            client
                .request(parts.method.clone(), url.clone())
                .headers(parts.headers.clone())
                .body(body.clone())
                .send()
        };
        let response = match send(&self.client) {
            Ok(response) => response,
            // A stale tailnet answer for the public service name: retry once
            // against its public addresses (see account_dns_fallback).
            Err(error) if error.is_connect() && !self.cancelled.load(Ordering::Acquire) => {
                match crate::account_dns_fallback::retry_client(&url, account_http_settings) {
                    Some(client) => send(&client).map_err(|error| account_transport_error(&error))?,
                    None => return Err(account_transport_error(&error)),
                }
            }
            Err(error) => return Err(account_transport_error(&error)),
        };
        if response.status().is_redirection()
            || response
                .content_length()
                .is_some_and(|n| n > RESPONSE_LIMIT)
        {
            return Err(fail());
        }
        let mut result = openidconnect::http::Response::builder().status(response.status());
        for (key, value) in response.headers() {
            result = result.header(key, value);
        }
        let mut bytes = Vec::new();
        response
            .take(RESPONSE_LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| fail())?;
        if bytes.len() as u64 > RESPONSE_LIMIT || self.cancelled.load(Ordering::Acquire) {
            return Err(fail());
        }
        result.body(bytes).map_err(|_| fail())
    }
}

fn account_transport_error(error: &(dyn std::error::Error + 'static)) -> io::Error {
    if crate::connection_errors::windows_connection_blocked(error) {
        // Preserve only the actionable typed cause through OIDC's error chain.
        // Keeping reqwest's original error would retain its URL and parameters.
        io::Error::from_raw_os_error(10013)
    } else {
        io::Error::other("Relay account request failed")
    }
}

enum Callback {
    Code(Zeroizing<String>),
    Denied,
    /// The service does not let this client ask for a long-lived login.
    InvalidScope,
}

/// A long-lived login that survives restarts and updates. An ordinary refresh
/// grant ends when the account service's browser session does (30 minutes
/// idle or 10 hours by default), so a saved sign-in rarely outlived a restart.
const OFFLINE_SCOPE: &str = "offline_access";
const SHORT_LOGIN_WARNING: &str = "This sign-in is short-lived. Relay may ask you to sign in again after closing. Renew your saved login in Account settings to request a long-lived sign-in.";

fn short_lived_login(tokens: &CoreTokenResponse, fallback: bool) -> bool {
    tokens.scopes().map_or(fallback, |scopes| !scopes.iter().any(|scope| scope.as_str() == OFFLINE_SCOPE))
}
const INVALID_SCOPE: &str = "The account service does not allow a long-lived sign-in for Relay.";

fn parse_callback(
    bytes: &[u8],
    host: &str,
    state: &CsrfToken,
    provider: &Provider,
) -> Result<Callback> {
    let text = std::str::from_utf8(bytes).map_err(|_| "Invalid sign-in callback.")?;
    let (head, body) = text
        .split_once("\r\n\r\n")
        .ok_or("Incomplete sign-in callback.")?;
    if !body.is_empty() {
        return Err("Invalid sign-in callback body.");
    }
    let mut lines = head.split("\r\n");
    let mut first = lines
        .next()
        .ok_or("Invalid sign-in callback.")?
        .split_whitespace();
    let (Some("GET"), Some(target), Some(version), None) =
        (first.next(), first.next(), first.next(), first.next())
    else {
        return Err("Invalid sign-in callback request.");
    };
    if !matches!(version, "HTTP/1.0" | "HTTP/1.1")
        || !target.starts_with(&format!("{CALLBACK_PATH}?"))
    {
        return Err("Invalid sign-in callback path.");
    }
    let mut headers = HashMap::new();
    for line in lines {
        let (key, value) = line
            .split_once(':')
            .ok_or("Invalid sign-in callback header.")?;
        if headers
            .insert(key.to_ascii_lowercase(), value.trim())
            .is_some()
        {
            return Err("Repeated sign-in callback header.");
        }
    }
    if headers.get("host") != Some(&host)
        || headers.contains_key("transfer-encoding")
        || headers
            .get("content-length")
            .is_some_and(|value| *value != "0")
    {
        return Err("Invalid sign-in callback origin.");
    }
    let url = Url::parse(&format!("http://{host}{target}"))
        .map_err(|_| "Invalid sign-in callback URL.")?;
    if url.fragment().is_some() || url.path() != CALLBACK_PATH {
        return Err("Invalid sign-in callback path.");
    }
    let mut params = HashMap::new();
    for (key, value) in url.query_pairs() {
        if params
            .insert(key.into_owned(), value.into_owned())
            .is_some()
        {
            return Err("Repeated sign-in callback parameter.");
        }
    }
    let returned_state = params
        .get("state")
        .ok_or("Missing sign-in callback state.")?;
    if !bool::from(returned_state.as_bytes().ct_eq(state.secret().as_bytes())) {
        return Err("Sign-in callback belongs to another attempt.");
    }
    if params
        .get("iss")
        .is_some_and(|issuer| issuer != provider.issuer.as_str())
    {
        return Err("Sign-in callback belongs to another service.");
    }
    match (params.remove("code"), params.remove("error")) {
        (Some(code), None) if !code.is_empty() && code.len() <= 4096 => {
            Ok(Callback::Code(Zeroizing::new(code)))
        }
        (None, Some(error)) if error == "invalid_scope" => Ok(Callback::InvalidScope),
        (None, Some(_)) => Ok(Callback::Denied),
        _ => Err("Invalid sign-in callback result."),
    }
}

fn reply(stream: &mut TcpStream, accepted: bool) {
    let body = if accepted {
        "<!doctype html><title>Relay account</title><h1>Return to Relay</h1><p>You can close this tab. Relay will check the sign-in result.</p>"
    } else {
        "<!doctype html><title>Relay account</title><h1>Sign-in request not accepted</h1><p>Return to Relay and continue the sign-in you started there.</p>"
    };
    let status = if accepted {
        "200 OK"
    } else {
        "400 Bad Request"
    };
    let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nContent-Security-Policy: default-src 'none'; frame-ancestors 'none'\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{body}", body.len());
}

fn wait_for_callback(
    listener: &TcpListener,
    state: &CsrfToken,
    provider: &Provider,
    cancelled: &AtomicBool,
) -> Result<Zeroizing<String>> {
    listener
        .set_nonblocking(true)
        .map_err(|_| "Cannot listen for Relay account sign-in.")?;
    let host = listener
        .local_addr()
        .map_err(|_| "Cannot identify Relay account callback.")?
        .to_string();
    let deadline = Instant::now() + SIGNIN_TIMEOUT;
    let mut requests = 0;
    while Instant::now() < deadline && !cancelled.load(Ordering::Acquire) {
        let mut stream = match listener.accept() {
            Ok((stream, address)) if address.ip().is_loopback() => stream,
            Ok(_) => continue,
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(20));
                continue;
            }
            Err(_) => return Err("The sign-in callback stopped. Try again."),
        };
        requests += 1;
        if requests > 64 {
            return Err("Too many invalid local sign-in callbacks. Start again.");
        }
        stream
            .set_nonblocking(false)
            .and_then(|()| stream.set_read_timeout(Some(Duration::from_millis(200))))
            .and_then(|()| stream.set_write_timeout(Some(Duration::from_millis(200))))
            .map_err(|_| "Cannot read the Relay account sign-in callback.")?;
        let read_deadline = Instant::now() + Duration::from_secs(2);
        let mut bytes = Zeroizing::new(Vec::new());
        let mut chunk = [0u8; 1024];
        while bytes.len() < 8192
            && Instant::now() < read_deadline
            && !cancelled.load(Ordering::Acquire)
        {
            match stream.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(n) => bytes.extend_from_slice(&chunk[..n]),
            }
            if bytes.windows(4).any(|window| window == b"\r\n\r\n") {
                break;
            }
        }
        let callback = parse_callback(&bytes, &host, state, provider);
        reply(&mut stream, callback.is_ok());
        match callback {
            Ok(Callback::Code(code)) => return Ok(code),
            Ok(Callback::Denied) => return Err("Browser sign-in was cancelled."),
            Ok(Callback::InvalidScope) => return Err(INVALID_SCOPE),
            Err(_) => {}
        }
    }
    Err(if cancelled.load(Ordering::Acquire) {
        "Sign-in cancelled."
    } else {
        "Browser sign-in timed out. Try again."
    })
}

fn checked_account(
    tokens: &CoreTokenResponse,
    verifier: &CoreIdTokenVerifier<'_>,
    nonce: &Nonce,
    provider: &Provider,
    refreshing: bool,
) -> Result<Account> {
    checked_account_at(tokens, verifier, nonce, provider, refreshing, chrono::Utc::now())
}

// A response retained during key discovery is checked at its receipt time to
// authenticate a rotated refresh credential. UI delivery still checks real time.
fn checked_account_at(
    tokens: &CoreTokenResponse,
    verifier: &CoreIdTokenVerifier<'_>,
    nonce: &Nonce,
    provider: &Provider,
    refreshing: bool,
    received_at: chrono::DateTime<chrono::Utc>,
) -> Result<Account> {
    let invalid = "The account service returned an invalid identity. Sign in again.";
    let verifier = verifier
        .clone()
        .set_time_fn(move || received_at)
        .set_allowed_algs([
            CoreJwsSigningAlgorithm::RsaSsaPkcs1V15Sha256,
            CoreJwsSigningAlgorithm::EdDsa,
        ])
        .set_issue_time_verifier_fn(move |issued| {
            if issued > received_at + chrono::Duration::seconds(60) {
                Err("Identity issued in the future.".into())
            } else {
                Ok(())
            }
        });
    let id = tokens.id_token().ok_or(invalid)?;
    let claims = id
        .claims(&verifier, |returned: Option<&Nonce>| {
            if returned.is_some_and(|value| {
                bool::from(value.secret().as_bytes().ct_eq(nonce.secret().as_bytes()))
            }) || (refreshing && returned.is_none())
            {
                Ok(())
            } else {
                Err("The identity nonce does not match this sign-in.".into())
            }
        })
        .map_err(|_| invalid)?;
    if let Some(expected) = claims.access_token_hash() {
        let actual = AccessTokenHash::from_token(
            tokens.access_token(),
            id.signing_alg().map_err(|_| invalid)?,
            id.signing_key(&verifier).map_err(|_| invalid)?,
        )
        .map_err(|_| invalid)?;
        if !bool::from(
            expected
                .as_str()
                .as_bytes()
                .ct_eq(actual.as_str().as_bytes()),
        ) {
            return Err(invalid);
        }
    }
    let handle = claims
        .preferred_username()
        .ok_or("This account needs a unique Relay username at the account service.")?
        .as_str();
    let subject = claims.subject().as_str();
    if !handle_valid(handle)
        || subject.is_empty()
        || subject.len() > 255
        || subject.chars().any(char::is_control)
    {
        return Err("The account service must supply a valid unique Relay username.");
    }
    Ok(Account {
        issuer: provider.issuer.to_string(),
        subject: subject.into(),
        handle: handle.into(),
        expires_at: claims.expiration().timestamp().max(0) as u64,
    })
}

/// Checks everything but this PC's clock: the identity as it was the moment the
/// service issued it. For keeping a saved sign-in only, never for showing or
/// handing out an account.
fn checked_account_when_issued(
    tokens: &CoreTokenResponse,
    verifier: &CoreIdTokenVerifier<'_>,
    nonce: &Nonce,
    provider: &Provider,
) -> Result<Account> {
    let invalid = "The account service returned an invalid identity. Sign in again.";
    // Read before the signature is checked; the check below then covers it.
    let issued = tokens
        .id_token()
        .and_then(|id| URL_SAFE_NO_PAD.decode(id.to_string().split('.').nth(1)?).ok())
        .and_then(|claims| serde_json::from_slice::<serde_json::Value>(&claims).ok())
        .and_then(|claims| claims["iat"].as_f64())
        .and_then(|at| chrono::DateTime::from_timestamp(at as i64, 0))
        .ok_or(invalid)?;
    checked_account_at(tokens, verifier, nonce, provider, true, issued)
}

type SavedSession = crate::credential_vault::CentralSession;
/// The account service ended the sign-in. Friends and communities have logins
/// of their own and stay open.
pub const SESSION_ENDED: &str = "Your Relay account session ended. Sign in again.";
const SAVE_WARNING: &str =
    "Relay could not remember your account on this PC. You can stay signed in for this session.";
const RETRY_WARNING: &str = "Reconnecting to your Relay account. Your saved sign-in is kept; you do not need to enter your password again.";
const CLOCK_WARNING: &str = "The clock on this PC does not match your Relay account service. Set the time in Windows, and Relay signs you in by itself. Your saved sign-in is kept.";
trait SessionStore: Send + Sync {
    fn load(&self) -> Result<Option<SavedSession>>;
    fn save(&self, saved: &SavedSession) -> Result<()>;
    fn forget(&self) -> Result<()>;
}
struct VaultStore(Option<Provider>);
impl SessionStore for VaultStore {
    fn load(&self) -> Result<Option<SavedSession>> {
        let Some(provider) = &self.0 else {
            return Ok(None);
        };
        crate::credential_vault::load_central_session(provider.issuer.as_str(), &provider.client_id)
            .map_err(|_| "Windows could not read your saved Relay account. Try again.")
    }
    fn save(&self, saved: &SavedSession) -> Result<()> {
        crate::credential_vault::save_central_session(saved).map_err(|_| SAVE_WARNING)
    }
    fn forget(&self) -> Result<()> {
        let Some(provider) = &self.0 else {
            return Ok(());
        };
        crate::credential_vault::forget_central_session(
            provider.issuer.as_str(),
            &provider.client_id,
        )
        .map_err(|_| "Windows could not remove your saved Relay account. Try signing out again.")
    }
}
struct PersistenceState {
    enabled: bool,
    current: Option<SavedSession>,
}
struct Persistence {
    state: Mutex<PersistenceState>,
    store: Arc<dyn SessionStore>,
    /// Waiting requests for a fresh signed identity from the running refresh
    /// loop (a server hosted on this PC signs the account in with it).
    proofs: ServerProofs,
}
/// One refresh serves every waiting request. A sender dropped without a
/// token means the saved login cannot give one now; the caller falls back to
/// the account page.
#[derive(Default)]
struct ServerProofs(Mutex<Vec<mpsc::SyncSender<Zeroizing<String>>>>);
impl ServerProofs {
    fn wanted(&self) -> bool {
        self.0.lock().is_ok_and(|waiting| !waiting.is_empty())
    }
    fn add(&self, waiting: mpsc::SyncSender<Zeroizing<String>>) -> bool {
        // Every refresh drains the list, so it stays short; it is bounded anyway.
        self.0
            .lock()
            .map(|mut all| {
                let room = all.len() < 8;
                if room {
                    all.push(waiting);
                }
                room
            })
            .unwrap_or(false)
    }
    fn deliver(&self, id_token: &str) {
        if let Ok(mut all) = self.0.lock() {
            for sender in all.drain(..) {
                let _ = sender.try_send(Zeroizing::new(id_token.to_owned()));
            }
        }
    }
    fn release(&self) {
        if let Ok(mut all) = self.0.lock() {
            all.clear();
        }
    }
}
/// Ends every waiting request when a refresh loop stops for any reason.
struct ReleaseProofs(Option<Arc<Persistence>>);
impl Drop for ReleaseProofs {
    fn drop(&mut self) {
        if let Some(persistence) = &self.0 {
            persistence.proofs.release();
        }
    }
}
impl Persistence {
    fn new(provider: Option<&Provider>) -> Self {
        Self {
            state: Mutex::new(PersistenceState {
                enabled: false,
                current: None,
            }),
            store: Arc::new(VaultStore(provider.cloned())),
            proofs: ServerProofs::default(),
        }
    }
    fn set_enabled(&self, enabled: bool) -> Result<()> {
        let mut state = self.state.lock().map_err(|_| SAVE_WARNING)?;
        state.enabled = enabled;
        if !enabled {
            self.store.forget()
        } else if let Some(saved) = &state.current {
            self.store.save(saved)
        } else {
            Ok(())
        }
    }
    fn update(&self, saved: SavedSession, cancel: &AtomicBool) -> Result<()> {
        let mut state = self.state.lock().map_err(|_| SAVE_WARNING)?;
        if cancel.load(Ordering::Acquire) {
            return Ok(());
        }
        state.current = Some(saved);
        if state.enabled {
            self.store.save(state.current.as_ref().unwrap())
        } else {
            Ok(())
        }
    }
    fn reject(&self, cancel: &AtomicBool) -> Result<()> {
        let mut state = self.state.lock().map_err(|_| SAVE_WARNING)?;
        if cancel.load(Ordering::Acquire) {
            return Ok(());
        }
        state.current = None;
        self.store.forget()
    }
    fn clear_ram(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.current = None;
        }
        self.proofs.release();
    }
}

enum Event {
    Browser(Url),
    Account(Account),
    Proof(LinkProof),
    Failed(&'static str),
    Warning(Option<&'static str>),
}

struct LinkRequest {
    nonce: String,
    expected: Account,
    recent_auth: bool,
}
pub struct LinkProof {
    pub id_token: Zeroizing<String>,
}
struct Job {
    cancel: Arc<AtomicBool>,
    events: mpsc::Receiver<Event>,
}
struct WorkerPermit;
impl Drop for WorkerPermit {
    fn drop(&mut self) {
        WORKERS.fetch_sub(1, Ordering::AcqRel);
    }
}

#[cfg(test)]
fn run(
    provider: Provider,
    cancel: Arc<AtomicBool>,
    events: &mpsc::SyncSender<Event>,
    port: u16,
) -> Result<()> {
    run_flow(provider, cancel, events, port, None)
}

#[cfg(test)]
fn run_flow(
    provider: Provider,
    cancel: Arc<AtomicBool>,
    events: &mpsc::SyncSender<Event>,
    port: u16,
    link: Option<LinkRequest>,
) -> Result<()> {
    run_flow_with_registration(provider, cancel, events, port, link, false)
}

#[cfg(test)]
fn run_flow_with_registration(
    provider: Provider,
    cancel: Arc<AtomicBool>,
    events: &mpsc::SyncSender<Event>,
    port: u16,
    link: Option<LinkRequest>,
    registration: bool,
) -> Result<()> {
    run_flow_persistent(provider, cancel, events, port, link, registration, None, None)
}
fn run_flow_persistent(
    provider: Provider,
    cancel: Arc<AtomicBool>,
    events: &mpsc::SyncSender<Event>,
    port: u16,
    link: Option<LinkRequest>,
    registration: bool,
    persistence: Option<Arc<Persistence>>,
    wake: Option<egui::Context>,
) -> Result<()> {
    let (client, http) = account_client_reusing(&provider, &cancel, true)?;
    let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port)).map_err(|_| {
        "Another browser sign-in is already using the local callback. Finish it and try again."
    })?;
    let callback = format!(
        "http://{}{CALLBACK_PATH}",
        listener
            .local_addr()
            .map_err(|_| "Cannot create sign-in callback.")?
    );
    let client = client.set_redirect_uri(
        RedirectUrl::new(callback).map_err(|_| "Cannot create sign-in callback.")?,
    );
    // Ask for a long-lived login unless this is only a linking proof. A service
    // that does not allow it answers before showing any page; then Relay asks
    // once more for an ordinary login, which lasts only while its session does.
    let mut offline = link.is_none();
    let (code, state, nonce, pkce) = loop {
        let (challenge, pkce) = PkceCodeChallenge::new_random_sha256();
        let requested_nonce = link
            .as_ref()
            .map(|request| Nonce::new(request.nonce.clone()))
            .unwrap_or_else(Nonce::new_random);
        let mut authorization = client
            .authorize_url(
                CoreAuthenticationFlow::AuthorizationCode,
                CsrfToken::new_random,
                || requested_nonce,
            )
            .add_scope(Scope::new("profile".into()))
            .set_pkce_challenge(challenge);
        if offline {
            authorization = authorization.add_scope(Scope::new(OFFLINE_SCOPE.into()));
        }
        if link.as_ref().is_some_and(|l| l.recent_auth) {
            authorization = authorization.set_max_age(Duration::from_secs(300));
        }
        if registration {
            authorization = authorization.add_extra_param("prompt", "create");
        }
        let (url, state, nonce) = authorization.url();
        if cancel.load(Ordering::Acquire) {
            return Err("Sign-in cancelled.");
        }
        events
            .try_send(Event::Browser(url))
            .map_err(|_| "Sign-in window closed.")?;
        // Open the browser now, not at the window's next periodic turn.
        if let Some(wake) = &wake {
            wake.request_repaint();
        }
        match wait_for_callback(&listener, &state, &provider, &cancel) {
            Err(error) if offline && error == INVALID_SCOPE => offline = false,
            result => break (result?, state, nonce, pkce),
        }
    };
    drop(listener);
    if cancel.load(Ordering::Acquire) {
        return Err("Sign-in cancelled.");
    }
    let tokens = client
        .exchange_code(AuthorizationCode::new(code.to_string()))
        .map_err(|_| "The account service cannot finish sign-in.")?
        .set_pkce_verifier(pkce)
        .request(&http)
        .map_err(|error| {
            crate::connection_errors::hint_or(
                &error,
                "The account service could not finish sign-in. Try again.",
            )
        })?;
    drop(code);
    drop(state);
    let verifier = client.id_token_verifier();
    let original = checked_account(&tokens, &verifier, &nonce, &provider, false)?;
    drop(verifier);
    if let Some(link) = link {
        if original.issuer != link.expected.issuer || original.subject != link.expected.subject {
            return Err(
                "Choose the same Relay account you signed into before linking this community.",
            );
        }
        if cancel.load(Ordering::Acquire) {
            return Err("Link cancelled.");
        }
        let id_token = tokens
            .id_token()
            .ok_or("The account service returned no identity proof.")?
            .to_string();
        events
            .try_send(Event::Proof(LinkProof {
                id_token: Zeroizing::new(id_token),
            }))
            .map_err(|_| "Account page closed.")?;
        return Ok(());
    }
    if cancel.load(Ordering::Acquire) {
        return Err("Sign-in cancelled.");
    }
    let saved = tokens.refresh_token().map(|token| SavedSession {
        issuer: provider.issuer.to_string(),
        client_id: provider.client_id.clone(),
        subject: original.subject.clone(),
        nonce: nonce.secret().clone(),
        refresh_token: token.secret().clone(),
        short_lived: short_lived_login(&tokens, !offline),
    });
    if let (Some(persistence), Some(saved)) = (&persistence, &saved) {
        if let Err(warning) = persistence.update(saved.clone(), &cancel) {
            let _ = events.try_send(Event::Warning(Some(warning)));
        } else if saved.short_lived && persistence.state.lock().is_ok_and(|s| s.enabled) {
            let _ = events.try_send(Event::Warning(Some(SHORT_LOGIN_WARNING)));
        }
    }
    if saved.is_none() {
        if let Some(persistence) = &persistence {
            if let Err(warning) = persistence.reject(&cancel) {
                let _ = events.try_send(Event::Warning(Some(warning)));
            }
        }
    }
    if saved.is_none()
        && persistence
            .as_ref()
            .is_some_and(|p| p.state.lock().is_ok_and(|s| s.enabled))
    {
        let _ = events.try_send(Event::Warning(Some("This account service did not provide a reusable sign-in. You may need to sign in after restarting Relay.")));
    }
    deliver_account(events, &cancel, original.clone())?;
    drop(tokens);
    let Some(saved) = saved else { return Ok(()) };
    refresh_session(
        client,
        http,
        cancel,
        events,
        saved,
        Some(original),
        persistence,
    )
}

type AccountClient = CoreClient<
    EndpointSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointMaybeSet,
    EndpointMaybeSet,
>;
/// Ends a saved login at the account service. Failures are ignored: the local
/// copy is deleted either way, and the service still expires the login.
fn revoke(provider: &Provider, saved: &SavedSession) {
    let Ok(http) = reqwest::blocking::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(10))
        .build()
    else {
        return;
    };
    let Ok(discovery) = provider
        .issuer
        .join(".well-known/openid-configuration")
        .map(|mut url| {
            // `join` replaces the last path segment; keep the realm path.
            url.set_path(&format!(
                "{}/.well-known/openid-configuration",
                provider.issuer.path().trim_end_matches('/')
            ));
            url
        })
    else {
        return;
    };
    let Some(endpoint) = http
        .get(discovery)
        .send()
        .ok()
        .and_then(|response| {
            // The same bound as every other account-service response.
            let mut bytes = Vec::new();
            response.take(RESPONSE_LIMIT + 1).read_to_end(&mut bytes).ok()?;
            (bytes.len() as u64 <= RESPONSE_LIMIT).then_some(())?;
            serde_json::from_slice::<serde_json::Value>(&bytes).ok()
        })
        .and_then(|metadata| metadata["revocation_endpoint"].as_str().map(str::to_owned))
        .and_then(|endpoint| Url::parse(&endpoint).ok())
        .filter(|endpoint| provider.allows(endpoint))
    else {
        return;
    };
    let token = Zeroizing::new(saved.refresh_token.clone());
    let _ = http
        .post(endpoint)
        .form(&[
            ("client_id", provider.client_id.as_str()),
            ("token", token.as_str()),
            ("token_type_hint", "refresh_token"),
        ])
        .send();
}

fn account_http_settings(
    builder: reqwest::blocking::ClientBuilder,
) -> reqwest::blocking::ClientBuilder {
    builder
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(10))
}

/// The account service's discovery answer from a recent sign-in or warm-up.
/// An interactive sign-in reuses it, so the browser opens at once instead of
/// after a round trip to the service. Refreshes still ask afresh.
static SIGN_IN_DISCOVERY: Mutex<Option<(String, CoreProviderMetadata, Instant)>> =
    Mutex::new(None);
const SIGN_IN_DISCOVERY_FOR: Duration = Duration::from_secs(30 * 60);
static WARMING: AtomicBool = AtomicBool::new(false);

fn kept_discovery(provider: &Provider) -> Option<CoreProviderMetadata> {
    let kept = SIGN_IN_DISCOVERY.lock().ok()?;
    let (issuer, metadata, at) = kept.as_ref()?;
    (issuer == provider.issuer.as_str() && at.elapsed() < SIGN_IN_DISCOVERY_FOR)
        .then(|| metadata.clone())
}

fn account_client(
    provider: &Provider,
    cancel: &Arc<AtomicBool>,
) -> Result<(AccountClient, Transport)> {
    account_client_reusing(provider, cancel, false)
}

fn account_client_reusing(
    provider: &Provider,
    cancel: &Arc<AtomicBool>,
    reuse: bool,
) -> Result<(AccountClient, Transport)> {
    let http = Transport {
        client: account_http_settings(reqwest::blocking::Client::builder())
            .build()
            .map_err(|_| "The Relay account connection could not start.")?,
        provider: provider.clone(),
        cancelled: cancel.clone(),
    };
    // Tests start a fresh fake service with its own keys on each run, and a
    // reused port must not hand one test another's keys.
    let kept = if reuse && !cfg!(test) {
        kept_discovery(provider)
    } else {
        None
    };
    let metadata = match kept {
        Some(metadata) => metadata,
        None => {
            let metadata = CoreProviderMetadata::discover(
                &IssuerUrl::new(provider.issuer.to_string())
                    .map_err(|_| "Invalid account service.")?,
                &http,
            )
            .map_err(|error| {
                crate::connection_errors::hint_or(
                    &error,
                    "Cannot reach the Relay account service. Check your connection, then try again.",
                )
            })?;
            if let Ok(mut kept) = SIGN_IN_DISCOVERY.lock() {
                *kept = Some((provider.issuer.to_string(), metadata.clone(), Instant::now()));
            }
            metadata
        }
    };
    // Discovery cannot select an unrelated browser destination or token endpoint.
    if !provider.allows(metadata.authorization_endpoint().url())
        || metadata
            .token_endpoint()
            .is_none_or(|url| !provider.allows(url.url()))
    {
        return Err("The account service returned an unsupported sign-in address.");
    }
    Ok((
        CoreClient::from_provider_metadata(
            metadata,
            ClientId::new(provider.client_id.clone()),
            None,
        ),
        http,
    ))
}

/// Ask the account service for its discovery answer in the background, so a
/// sign-in started soon after opens the browser without waiting for it.
fn warm_up_discovery(provider: &Provider) {
    if kept_discovery(provider).is_some() || WARMING.swap(true, Ordering::AcqRel) {
        return;
    }
    let provider = provider.clone();
    thread::spawn(move || {
        let cancel = Arc::new(AtomicBool::new(false));
        let _ = account_client_reusing(&provider, &cancel, false);
        WARMING.store(false, Ordering::Release);
    });
}

// A paused UI must not turn a valid refresh into a signed-out worker. Warnings
// are best effort/coalesced; signed identity delivery waits with cancellation.
fn deliver_account(
    events: &mpsc::SyncSender<Event>,
    cancel: &AtomicBool,
    account: Account,
) -> Result<()> {
    let mut event = Event::Account(account);
    loop {
        if cancel.load(Ordering::Acquire) {
            return Ok(());
        }
        match events.try_send(event) {
            Ok(()) => return Ok(()),
            Err(mpsc::TrySendError::Disconnected(_)) => return Err("Sign-in window closed."),
            Err(mpsc::TrySendError::Full(pending)) => {
                event = pending;
                thread::sleep(Duration::from_millis(100));
            }
        }
    }
}

fn retry_pause(cancel: &AtomicBool, attempt: u32) -> bool {
    let seconds = match attempt {
        0 => 1,
        1 => 2,
        2 => 5,
        3 => 10,
        _ => 30,
    };
    let until = Instant::now() + Duration::from_secs(seconds);
    while Instant::now() < until {
        if cancel.load(Ordering::Acquire) {
            return false;
        }
        thread::sleep(Duration::from_millis(100));
    }
    !cancel.load(Ordering::Acquire)
}

fn resume_flow(
    provider: Provider,
    cancel: Arc<AtomicBool>,
    events: &mpsc::SyncSender<Event>,
    saved: SavedSession,
    persistence: Arc<Persistence>,
) -> Result<()> {
    let mut attempt = 0;
    loop {
        if cancel.load(Ordering::Acquire) {
            return Ok(());
        }
        match account_client(&provider, &cancel) {
            Ok((client, http)) => {
                return refresh_session(
                    client,
                    http,
                    cancel,
                    events,
                    saved,
                    None,
                    Some(persistence),
                )
            }
            Err(_) => {
                if attempt == 0 {
                    let _ = events.try_send(Event::Warning(Some(RETRY_WARNING)));
                }
                if !retry_pause(&cancel, attempt) {
                    return Ok(());
                }
                attempt = attempt.saturating_add(1);
            }
        }
    }
}

fn refresh_session(
    mut client: AccountClient,
    mut http: Transport,
    cancel: Arc<AtomicBool>,
    events: &mpsc::SyncSender<Event>,
    mut saved: SavedSession,
    mut account: Option<Account>,
    persistence: Option<Arc<Persistence>>,
) -> Result<()> {
    let nonce = Nonce::new(saved.nonce.clone());
    let _release = ReleaseProofs(persistence.clone());
    let mut attempt = 0;
    loop {
        if cancel.load(Ordering::Acquire) {
            return Ok(());
        }
        let now = chrono::Utc::now().timestamp().max(0) as u64;
        let proof_wanted = persistence.as_ref().is_some_and(|p| p.proofs.wanted());
        if !proof_wanted
            && account
                .as_ref()
                .is_some_and(|a| now < a.expires_at.saturating_sub(30))
        {
            thread::sleep(Duration::from_millis(100));
            continue;
        }
        let token = openidconnect::RefreshToken::new(saved.refresh_token.clone());
        let result = client
            .exchange_refresh_token(&token)
            .map_err(|_| "This account needs a new sign-in.")?
            .request(&http);
        let refreshed = match result {
            Ok(tokens) => tokens,
            Err(openidconnect::RequestTokenError::ServerResponse(error))
                if *error.error() == openidconnect::core::CoreErrorResponseType::InvalidGrant =>
            {
                if let Some(persistence) = &persistence {
                    persistence.reject(&cancel)?;
                }
                return Err(SESSION_ENDED);
            }
            Err(_) => {
                if attempt == 0 {
                    let _ = events.try_send(Event::Warning(Some(RETRY_WARNING)));
                }
                if !retry_pause(&cancel, attempt) {
                    return Ok(());
                }
                attempt = attempt.saturating_add(1);
                continue;
            }
        };
        let received_at = chrono::Utc::now();
        let mut identity = checked_account_at(&refreshed, &client.id_token_verifier(), &nonce, &http.provider, true, received_at);
        if identity.is_err() {
            // Discovery keys belong to the worker's start time. A provider can
            // rotate them while Relay is open. Retry this SAME signed response
            // with fresh trusted metadata before rejecting the remembered login.
            // A temporary discovery outage must neither delete the credential
            // nor exchange an already-rotated refresh token a second time.
            let mut discovery_attempt = 0;
            loop {
                if cancel.load(Ordering::Acquire) { return Ok(()); }
                match account_client(&http.provider, &cancel) {
                    Ok((fresh_client, fresh_http)) => {
                        identity = checked_account_at(&refreshed, &fresh_client.id_token_verifier(), &nonce, &fresh_http.provider, true, received_at);
                        client = fresh_client;
                        http = fresh_http;
                        break;
                    }
                    Err(_) => {
                        if discovery_attempt == 0 {
                            let _ = events.try_send(Event::Warning(Some(RETRY_WARNING)));
                        }
                        if !retry_pause(&cancel, discovery_attempt) { return Ok(()); }
                        discovery_attempt = discovery_attempt.saturating_add(1);
                    }
                }
            }
        }
        // A wrong clock on this PC makes a good identity look expired or issued
        // in the future. The service has just accepted the sign-in, so that must
        // not delete it.
        let in_time = identity.as_ref().is_ok_and(|next| next.expires_at > received_at.timestamp().max(0) as u64 + 30);
        let next = match identity.or_else(|_| checked_account_when_issued(&refreshed, &client.id_token_verifier(), &nonce, &http.provider)) {
            Ok(next) if next.subject == saved.subject => next,
            _ => {
                if let Some(persistence) = &persistence {
                    persistence.reject(&cancel)?;
                }
                return Err("The account session changed. Sign in again.");
            }
        };
        if cancel.load(Ordering::Acquire) {
            return Ok(());
        }
        if let Some(rotated) = refreshed.refresh_token() {
            use zeroize::Zeroize;
            saved.refresh_token.zeroize();
            saved.refresh_token = rotated.secret().clone();
        }
        saved.short_lived = short_lived_login(&refreshed, saved.short_lived);
        let warning = persistence
            .as_ref()
            .and_then(|p| p.update(saved.clone(), &cancel).err()
                .or_else(|| (saved.short_lived && p.state.lock().is_ok_and(|s| s.enabled)).then_some(SHORT_LOGIN_WARNING)));
        if !in_time {
            // The rotated credential is saved above; ask again until the clock is right.
            let _ = events.try_send(Event::Warning(Some(CLOCK_WARNING)));
            account = None;
            if !retry_pause(&cancel, attempt) {
                return Ok(());
            }
            attempt = attempt.saturating_add(1);
            continue;
        }
        if warning.is_some() || attempt > 0 || persistence.is_some() {
            let _ = events.try_send(Event::Warning(warning));
        }
        if cancel.load(Ordering::Acquire) {
            return Ok(());
        }
        if !account_ready_now(&next) {
            // Metadata recovery can outlive this ID token. Its verified refresh
            // rotation is now saved; obtain a fresh identity before showing it.
            account = None;
            attempt = 0;
            continue;
        }
        deliver_account(events, &cancel, next.clone())?;
        // Only an identity verified above, for the saved subject, is handed out.
        if let (Some(persistence), Some(id_token)) = (&persistence, refreshed.id_token()) {
            persistence.proofs.deliver(&id_token.to_string());
        }
        account = Some(next);
        attempt = 0;
    }
}

fn account_ready_now(account: &Account) -> bool {
    account.expires_at > (chrono::Utc::now().timestamp().max(0) as u64).saturating_add(30)
}

pub struct Controller {
    pub provider: Option<Provider>,
    pub account: Option<Account>,
    pub error: Option<&'static str>,
    pub warning: Option<&'static str>,
    persistence: Arc<Persistence>,
    last_identity: Option<(String, String)>,
    account_changed: bool,
    resuming: bool,
    job: Option<Job>,
    waiting: bool,
    browser_ready: bool,
    link_proof: Option<LinkProof>,
}

impl Default for Controller {
    fn default() -> Self {
        match Provider::configured() {
            Ok(provider) => Self {
                persistence: Arc::new(Persistence::new(provider.as_ref())),
                provider,
                account: None,
                error: None,
                warning: None,
                last_identity: None,
                account_changed: false,
                resuming: false,
                job: None,
                waiting: false,
                browser_ready: false,
                link_proof: None,
            },
            Err(error) => Self {
                persistence: Arc::new(Persistence::new(None)),
                provider: None,
                account: None,
                error: Some(error),
                warning: None,
                last_identity: None,
                account_changed: false,
                resuming: false,
                job: None,
                waiting: false,
                browser_ready: false,
                link_proof: None,
            },
        }
    }
}

impl Controller {
    pub fn waiting(&self) -> bool {
        self.waiting
    }

    pub fn browser_ready(&self) -> bool {
        self.browser_ready
    }

    pub fn set_remember(&mut self, remember: bool) -> Result<()> {
        let result = self.persistence.set_enabled(remember);
        self.warning = result.as_ref().err().copied();
        result
    }
    pub fn resuming(&self) -> bool {
        self.resuming
    }
    pub fn short_lived_login(&self) -> bool {
        self.persistence.state.lock().is_ok_and(|state| state.enabled
            && state.current.as_ref().is_some_and(|saved| saved.short_lived))
    }
    /// A different signed global identity must not inherit old community sessions.
    pub fn take_account_change(&mut self) -> bool {
        std::mem::take(&mut self.account_changed)
    }
    #[cfg(test)]
    pub(crate) fn owned(provider: Provider) -> Self {
        Self {
            persistence: Arc::new(Persistence::new(Some(&provider))),
            provider: Some(provider),
            account: None,
            error: None,
            warning: None,
            last_identity: None,
            account_changed: false,
            resuming: false,
            job: None,
            waiting: false,
            browser_ready: false,
            link_proof: None,
        }
    }
    /// Fetch the account service's sign-in details ahead of a sign-in.
    pub fn warm_up(&self) {
        if let Some(provider) = &self.provider {
            warm_up_discovery(provider);
        }
    }
    pub fn start_remembered(&mut self, ctx: egui::Context, remember: bool) {
        let _ = self.set_remember(remember);
        self.start(ctx);
    }
    pub fn start_registration_remembered(&mut self, ctx: egui::Context, remember: bool) {
        let _ = self.set_remember(remember);
        self.start_registration(ctx);
    }
    /// Restore via a fresh signed token response; never opens a browser.
    /// True means a worker started, not that a cached identity was trusted.
    pub fn resume(&mut self, ctx: egui::Context, remember: bool) -> bool {
        if let Err(warning) = self.set_remember(remember) {
            self.warning = Some(warning);
        }
        if !remember {
            return false;
        }
        let Some(provider) = self.provider.clone() else {
            return false;
        };
        self.disconnect();
        let saved = match self.persistence.store.load() {
            Ok(Some(saved)) => saved,
            Ok(None) => return false,
            Err(error) => {
                self.error = Some(error);
                return false;
            }
        };
        if saved.issuer != provider.issuer.as_str() || saved.client_id != provider.client_id {
            self.error = Some("The saved Relay account does not match this sign-in service.");
            return false;
        }
        self.last_identity = Some((saved.issuer.clone(), saved.subject.clone()));
        let persistence = self.persistence.clone();
        self.launch_job(ctx, true, move |cancel, tx| {
            resume_flow(provider, cancel, tx, saved, persistence)
        })
    }
    /// Explicit sign-out only. Cancellation and application shutdown keep the vault.
    pub fn forget(&mut self) -> Result<()> {
        let saved = self
            .persistence
            .state
            .lock()
            .ok()
            .and_then(|state| state.current.clone())
            .or_else(|| self.persistence.store.load().ok().flatten());
        if let (Some(provider), Some(saved)) = (self.provider.clone(), saved) {
            // A long-lived login stays valid at the service until it is revoked;
            // deleting the local copy alone would leave it usable for 30 days.
            thread::spawn(move || revoke(&provider, &saved));
        }
        self.disconnect();
        self.last_identity = None;
        self.account_changed = false;
        self.set_remember(false)
    }

    pub fn start(&mut self, ctx: egui::Context) {
        self.start_job(ctx, None);
    }
    pub fn start_registration(&mut self, ctx: egui::Context) {
        self.start_job_kind(ctx, None, true);
    }

    pub fn start_link(&mut self, ctx: egui::Context, nonce: String, expected: Account) {
        if nonce.len() > 512 || !nonce.starts_with("relay-link-v1:") {
            self.error = Some("This community returned an invalid linking challenge.");
            return;
        }
        self.start_job(
            ctx,
            Some(LinkRequest {
                nonce,
                expected,
                recent_auth: true,
            }),
        );
    }

    pub fn start_community(&mut self, ctx: egui::Context, nonce: String, expected: Account) {
        if nonce.len() > 512 || !nonce.starts_with("relay-login-v1:") {
            self.error = Some("Invalid server sign-in challenge.");
            return;
        }
        self.start_job(
            ctx,
            Some(LinkRequest {
                nonce,
                expected,
                recent_auth: false,
            }),
        );
    }

    pub fn take_link_proof(&mut self) -> Option<LinkProof> {
        self.link_proof.take()
    }

    /// A fresh signed identity of the signed-in account from the saved login's
    /// own refresh loop, without any page. Only a server hosted on this PC
    /// accepts it, together with its local control secret; every other server
    /// needs the destination-bound proof of `start_community`. None when there
    /// is no saved login running (then the account page is used).
    pub fn request_server_proof(&self) -> Option<mpsc::Receiver<Zeroizing<String>>> {
        let running = self.job.is_some() && self.account.is_some() && !self.resuming;
        let saved = self
            .persistence
            .state
            .lock()
            .is_ok_and(|state| state.current.is_some());
        if !running || !saved {
            return None;
        }
        let (sender, receiver) = mpsc::sync_channel(1);
        self.persistence.proofs.add(sender).then_some(receiver)
    }

    fn start_job(&mut self, ctx: egui::Context, link: Option<LinkRequest>) {
        self.start_job_kind(ctx, link, false);
    }
    fn start_job_kind(
        &mut self,
        ctx: egui::Context,
        link: Option<LinkRequest>,
        registration: bool,
    ) {
        let Some(provider) = self.provider.clone() else {
            return;
        };
        let persistence = link.is_none().then(|| self.persistence.clone());
        let wake = ctx.clone();
        self.launch_job(ctx, false, move |cancel, tx| {
            run_flow_persistent(
                provider,
                cancel,
                tx,
                CALLBACK_PORT,
                link,
                registration,
                persistence,
                Some(wake),
            )
        });
    }
    fn launch_job(
        &mut self,
        ctx: egui::Context,
        resuming: bool,
        task: impl FnOnce(Arc<AtomicBool>, &mpsc::SyncSender<Event>) -> Result<()> + Send + 'static,
    ) -> bool {
        self.disconnect();
        if WORKERS
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| {
                (n < 2).then_some(n + 1)
            })
            .is_err()
        {
            self.error = Some("The previous sign-in is finishing. Try again shortly.");
            return false;
        }
        let (tx, rx) = mpsc::sync_channel(4);
        let cancel = Arc::new(AtomicBool::new(false));
        self.job = Some(Job {
            cancel: cancel.clone(),
            events: rx,
        });
        self.waiting = true;
        self.resuming = resuming;
        ctx.request_repaint();
        thread::spawn(move || {
            let _permit = WorkerPermit;
            if let Err(error) = task(cancel.clone(), &tx) {
                if !cancel.load(Ordering::Acquire) {
                    let _ = tx.try_send(Event::Failed(error));
                }
            }
            ctx.request_repaint();
        });
        true
    }

    /// The caller opens this URL only for its explicit Sign in action. Polling
    /// does not touch browsers, media, community sessions or persistent storage.
    pub fn poll(&mut self) -> Option<Url> {
        let mut browser = None;
        let mut terminal = false;
        if let Some(job) = &self.job {
            loop {
                match job.events.try_recv() {
                    Ok(Event::Browser(url)) => {
                        self.browser_ready = true;
                        browser = Some(url);
                    }
                    Ok(Event::Account(account)) => {
                        let identity = (account.issuer.clone(), account.subject.clone());
                        self.account_changed |= self
                            .last_identity
                            .as_ref()
                            .is_some_and(|last| last != &identity);
                        self.last_identity = Some(identity);
                        self.resuming = false;
                        self.account = Some(account);
                        self.error = None;
                        self.waiting = false;
                    }
                    Ok(Event::Proof(proof)) => {
                        self.link_proof = Some(proof);
                        self.waiting = false;
                        terminal = true;
                        break;
                    }
                    Ok(Event::Warning(warning)) => self.warning = warning,
                    Ok(Event::Failed(error)) => {
                        self.resuming = false;
                        self.error = Some(error);
                        self.waiting = false;
                        terminal = true;
                        break;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => {
                        self.waiting = false;
                        terminal = true;
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                }
            }
        }
        if terminal {
            self.job = None;
        }
        if self.account.as_ref().is_some_and(|account| {
            account.expires_at <= chrono::Utc::now().timestamp().max(0) as u64
        }) {
            self.account = None;
            if self.job.is_some() {
                self.resuming = true;
                self.waiting = true;
                self.warning = Some(RETRY_WARNING);
            } else {
                self.error
                    .get_or_insert(SESSION_ENDED);
            }
        }
        browser
    }

    pub fn disconnect(&mut self) {
        if let Some(job) = self.job.take() {
            job.cancel.store(true, Ordering::Release);
        }
        self.persistence.clear_ram();
        self.resuming = false;
        self.account = None;
        self.error = None;
        self.waiting = false;
        self.browser_ready = false;
        self.link_proof = None;
    }
}
impl Drop for Controller {
    fn drop(&mut self) {
        self.disconnect();
    }
}

#[cfg(test)]
#[path = "central_account_tests.rs"]
mod tests;
