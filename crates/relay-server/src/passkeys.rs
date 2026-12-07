//! Passkeys (WebAuthn, ES256 only) for confirming it's you and for signing in
//! without a password.
//!
//! Relay's app is a native Windows program, so it talks to Windows Hello
//! through `webauthn.dll` and writes the client data itself. Each community
//! has its own relying-party ID, derived from its stable server ID so it
//! survives host moves, and the app reports the origin `relay://<rp id>`.
//! Attestation is not requested ("none"): we trust the credential the member
//! registered while signed in, as WebAuthn does for consumer passkeys.
//!
//! Every ceremony uses a single-use challenge that expires after 5 minutes.
//! Registration and confirmation challenges are bound to the session that
//! asked for them; sign-in challenges are bound to nothing but themselves.
use super::*;
use p256::ecdsa::{signature::Verifier, Signature, VerifyingKey};
use serde_json::{json, Value};

const CHALLENGE_SECONDS: u64 = 5 * 60;
const MAX_PENDING: usize = 1024;
pub(super) const MAX_PER_ACCOUNT: u32 = 10;
const MAX_NAME_CHARS: usize = 64;
/// COSE algorithm -7: ECDSA with SHA-256 on P-256.
const ES256: i64 = -7;
const FLAG_USER_PRESENT: u8 = 0x01;
const FLAG_USER_VERIFIED: u8 = 0x04;
const FLAG_ATTESTED: u8 = 0x40;

pub(super) fn migrate(tx: &Connection) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS passkeys(id TEXT PRIMARY KEY,user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,name TEXT NOT NULL,public_key BLOB NOT NULL,sign_count INTEGER NOT NULL DEFAULT 0,created_at TEXT NOT NULL,last_used_at TEXT);
         CREATE INDEX IF NOT EXISTS passkeys_by_user ON passkeys(user_id);",
    )
}

// ---- Challenges ----

#[derive(Clone, PartialEq, Eq, Debug)]
enum Purpose {
    Register { user: String, session: String },
    Confirm { user: String, session: String },
    SignIn,
}
struct Pending {
    purpose: Purpose,
    expires: u64,
}
static PENDING: Mutex<Option<HashMap<String, Pending>>> = Mutex::new(None);

fn issue(purpose: Purpose) -> ApiResult<String> {
    let mut random = [0u8; 32];
    OsRng.fill_bytes(&mut random);
    let challenge = URL_SAFE_NO_PAD.encode(random);
    let mut guard = PENDING.lock().unwrap_or_else(|e| e.into_inner());
    let map = guard.get_or_insert_with(HashMap::new);
    let current = now();
    map.retain(|_, pending| pending.expires > current);
    // One open ceremony per session and purpose; a new one replaces it.
    map.retain(|_, pending| pending.purpose != purpose || matches!(purpose, Purpose::SignIn));
    if map.len() >= MAX_PENDING {
        return Err(ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "Too many passkey requests are open. Try again in a minute.",
        ));
    }
    map.insert(
        challenge.clone(),
        Pending {
            purpose,
            expires: current + CHALLENGE_SECONDS,
        },
    );
    Ok(challenge)
}

/// Takes the challenge named in the client data. It can't be used twice,
/// even when the ceremony then fails.
fn take(challenge: &str) -> Option<Purpose> {
    let mut guard = PENDING.lock().unwrap_or_else(|e| e.into_inner());
    let pending = guard.as_mut()?.remove(challenge)?;
    (pending.expires > now()).then_some(pending.purpose)
}

fn invalid() -> ApiError {
    ApiError::new(
        StatusCode::UNAUTHORIZED,
        "The passkey couldn't be verified. Try again.",
    )
}

// ---- Relying party ----

/// The community's relying-party ID: a stable, DNS-label-shaped name.
pub(super) fn rp_id(db: &Connection) -> ApiResult<String> {
    let server = server_id(db)?;
    let digest = Sha256::digest(format!("relay-passkey-rp-v1\0{server}").as_bytes());
    let hex: String = digest[..8].iter().map(|b| format!("{b:02x}")).collect();
    Ok(format!("relay-{hex}"))
}
fn origin(rp_id: &str) -> String {
    format!("relay://{rp_id}")
}

// ---- Minimal CBOR reader (definite lengths only, as WebAuthn requires) ----

#[derive(Debug, PartialEq)]
enum Cbor {
    Int(i64),
    Bytes(Vec<u8>),
    Text(String),
    Array(Vec<Cbor>),
    Map(Vec<(Cbor, Cbor)>),
    Simple(u8),
}
struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}
impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, at: 0 }
    }
    fn byte(&mut self) -> Option<u8> {
        let b = *self.data.get(self.at)?;
        self.at += 1;
        Some(b)
    }
    fn bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(n)?;
        let slice = self.data.get(self.at..end)?;
        self.at = end;
        Some(slice)
    }
    fn argument(&mut self, info: u8) -> Option<u64> {
        Some(match info {
            0..=23 => u64::from(info),
            24 => u64::from(self.byte()?),
            25 => u64::from(u16::from_be_bytes(self.bytes(2)?.try_into().ok()?)),
            26 => u64::from(u32::from_be_bytes(self.bytes(4)?.try_into().ok()?)),
            27 => u64::from_be_bytes(self.bytes(8)?.try_into().ok()?),
            _ => return None,
        })
    }
    fn item(&mut self, depth: u8) -> Option<Cbor> {
        if depth > 8 {
            return None;
        }
        let head = self.byte()?;
        let (major, info) = (head >> 5, head & 0x1f);
        if major == 7 {
            return (info < 24).then_some(Cbor::Simple(info));
        }
        let value = self.argument(info)?;
        // No item can be longer than what is left to read.
        let remaining = (self.data.len() - self.at) as u64;
        Some(match major {
            0 => Cbor::Int(i64::try_from(value).ok()?),
            1 => Cbor::Int(-1 - i64::try_from(value).ok()?),
            2 if value <= remaining => Cbor::Bytes(self.bytes(value as usize)?.to_vec()),
            3 if value <= remaining => {
                Cbor::Text(String::from_utf8(self.bytes(value as usize)?.to_vec()).ok()?)
            }
            4 if value <= remaining => {
                let mut items = Vec::with_capacity(value as usize);
                for _ in 0..value {
                    items.push(self.item(depth + 1)?);
                }
                Cbor::Array(items)
            }
            5 if value <= remaining => {
                let mut items = Vec::with_capacity(value as usize);
                for _ in 0..value {
                    let key = self.item(depth + 1)?;
                    items.push((key, self.item(depth + 1)?));
                }
                Cbor::Map(items)
            }
            _ => return None,
        })
    }
}
fn lookup<'a>(map: &'a [(Cbor, Cbor)], key: &Cbor) -> Option<&'a Cbor> {
    map.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

// ---- WebAuthn checks ----

struct AuthData<'a> {
    flags: u8,
    sign_count: u32,
    /// Credential ID and SEC1 public key, only in registration data.
    credential: Option<(Vec<u8>, Vec<u8>)>,
    _raw: &'a [u8],
}

/// A COSE EC2 P-256 ES256 key, as an uncompressed SEC1 point.
fn cose_es256(reader: &mut Reader<'_>) -> Option<Vec<u8>> {
    let Cbor::Map(key) = reader.item(0)? else {
        return None;
    };
    let field = |n: i64| lookup(&key, &Cbor::Int(n));
    if field(1) != Some(&Cbor::Int(2)) || field(3) != Some(&Cbor::Int(ES256)) || field(-1) != Some(&Cbor::Int(1)) {
        return None;
    }
    let (Some(Cbor::Bytes(x)), Some(Cbor::Bytes(y))) = (field(-2), field(-3)) else {
        return None;
    };
    if x.len() != 32 || y.len() != 32 {
        return None;
    }
    let point = [&[4u8][..], x, y].concat();
    VerifyingKey::from_sec1_bytes(&point).ok()?;
    Some(point)
}

fn auth_data<'a>(raw: &'a [u8], rp_id: &str) -> Option<AuthData<'a>> {
    let mut reader = Reader::new(raw);
    let rp_hash = reader.bytes(32)?;
    if rp_hash != Sha256::digest(rp_id.as_bytes()).as_slice() {
        return None;
    }
    let flags = reader.byte()?;
    let sign_count = u32::from_be_bytes(reader.bytes(4)?.try_into().ok()?);
    // A passkey stands in for a password and a second factor: Windows Hello
    // must have checked both presence and the person (PIN, face or finger).
    if flags & FLAG_USER_PRESENT == 0 || flags & FLAG_USER_VERIFIED == 0 {
        return None;
    }
    let credential = if flags & FLAG_ATTESTED != 0 {
        let _aaguid = reader.bytes(16)?;
        let length = u16::from_be_bytes(reader.bytes(2)?.try_into().ok()?) as usize;
        if length == 0 || length > 1023 {
            return None;
        }
        let id = reader.bytes(length)?.to_vec();
        let key = cose_es256(&mut reader)?;
        Some((id, key))
    } else {
        None
    };
    Some(AuthData {
        flags,
        sign_count,
        credential,
        _raw: raw,
    })
}

/// Checks the app's client data and returns the challenge it carries.
fn client_data(raw: &[u8], kind: &str, rp_id: &str) -> Option<String> {
    let value: Value = serde_json::from_slice(raw).ok()?;
    if value["type"] != kind
        || value["origin"] != origin(rp_id).as_str()
        || value["crossOrigin"].as_bool() == Some(true)
    {
        return None;
    }
    value["challenge"].as_str().map(str::to_owned)
}

fn decode(field: &str) -> ApiResult<Vec<u8>> {
    if field.len() > 64 * 1024 {
        return Err(invalid());
    }
    URL_SAFE_NO_PAD
        .decode(field.trim_end_matches('='))
        .map_err(|_| invalid())
}

// ---- Wire types ----

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Registration {
    name: String,
    client_data_json: String,
    attestation_object: String,
}

/// A passkey signature, from `webauthn.get`. All fields are base64url.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Assertion {
    credential_id: String,
    client_data_json: String,
    authenticator_data: String,
    signature: String,
    #[serde(default)]
    user_handle: Option<String>,
}

fn options(db: &Connection, challenge: String) -> ApiResult<Value> {
    let rp_id = rp_id(db)?;
    Ok(json!({
        "challenge": challenge,
        "rp_id": rp_id,
        "origin": origin(&rp_id),
        "timeout_ms": CHALLENGE_SECONDS * 1000,
    }))
}

/// The user's passkey IDs, so Windows doesn't offer one twice or offers only these.
fn credential_ids(db: &Connection, user: &str) -> ApiResult<Vec<String>> {
    let mut q = db.prepare("SELECT id FROM passkeys WHERE user_id=?1 ORDER BY created_at")?;
    let ids = q.query_map([user], |r| r.get(0))?.collect::<Result<_, _>>()?;
    Ok(ids)
}

// ---- Handlers ----

pub(super) async fn list(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let auth = state.auth(&headers)?;
    let db = lock(&state.0.db);
    let mut q = db.prepare("SELECT id,name,created_at,last_used_at FROM passkeys WHERE user_id=?1 ORDER BY created_at")?;
    let rows: Vec<Value> = q
        .query_map([&auth.user.id], |r| {
            Ok(json!({
                "id": r.get::<_, String>(0)?,
                "name": r.get::<_, String>(1)?,
                "created_at": r.get::<_, String>(2)?,
                "last_used_at": r.get::<_, Option<String>>(3)?,
            }))
        })?
        .collect::<Result<_, _>>()?;
    Ok(Json(json!({ "passkeys": rows, "rp_id": rp_id(&db)? })))
}

/// Adding a passkey needs a recent confirmation, like any sign-in change.
pub(super) async fn register_options(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let auth = state.auth(&headers)?;
    let db = lock(&state.0.db);
    account_safety::require_confirmation(&db, &auth)?;
    let count: u32 = db.query_row("SELECT COUNT(*) FROM passkeys WHERE user_id=?1", [&auth.user.id], |r| r.get(0))?;
    if count >= MAX_PER_ACCOUNT {
        return Err(bad("You can have up to 10 passkeys. Remove one first."));
    }
    let challenge = issue(Purpose::Register {
        user: auth.user.id.clone(),
        session: auth.token_hash.clone(),
    })?;
    let mut value = options(&db, challenge)?;
    let user = get_user(&db, &auth.user.id)?;
    value["rp_name"] = json!(crate::server_settings::presentation(&db, &state.0.name)?.name);
    value["user"] = json!({
        "id": URL_SAFE_NO_PAD.encode(auth.user.id.as_bytes()),
        "name": user.username,
        "display_name": if user.profile.display_name.is_empty() { user.username.clone() } else { user.profile.display_name.clone() },
    });
    value["exclude"] = json!(credential_ids(&db, &auth.user.id)?);
    Ok(Json(value))
}

pub(super) async fn register(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<Registration>,
) -> ApiResult<Json<Value>> {
    let auth = state.auth(&headers)?;
    let name = input.name.trim().to_owned();
    if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
        return Err(bad("Give the passkey a name of up to 64 characters"));
    }
    let client = decode(&input.client_data_json)?;
    let attestation = decode(&input.attestation_object)?;
    let mut db = lock(&state.0.db);
    let rp_id = rp_id(&db)?;
    let challenge = client_data(&client, "webauthn.create", &rp_id).ok_or_else(invalid)?;
    if take(&challenge)
        != Some(Purpose::Register {
            user: auth.user.id.clone(),
            session: auth.token_hash.clone(),
        })
    {
        return Err(invalid());
    }
    let Some(Cbor::Map(object)) = Reader::new(&attestation).item(0) else {
        return Err(invalid());
    };
    let Some(Cbor::Bytes(raw)) = lookup(&object, &Cbor::Text("authData".into())) else {
        return Err(invalid());
    };
    let data = auth_data(raw, &rp_id).ok_or_else(invalid)?;
    let (credential, key) = data.credential.ok_or_else(invalid)?;
    let id = URL_SAFE_NO_PAD.encode(&credential);
    let tx = db.transaction()?;
    account_safety::require_confirmation(&tx, &auth)?;
    let count: u32 = tx.query_row("SELECT COUNT(*) FROM passkeys WHERE user_id=?1", [&auth.user.id], |r| r.get(0))?;
    if count >= MAX_PER_ACCOUNT {
        return Err(bad("You can have up to 10 passkeys. Remove one first."));
    }
    if tx
        .query_row("SELECT 1 FROM passkeys WHERE id=?1", [&id], |_| Ok(()))
        .optional()?
        .is_some()
    {
        return Err(bad("This passkey is already registered"));
    }
    tx.execute(
        "INSERT INTO passkeys(id,user_id,name,public_key,sign_count,created_at) VALUES(?1,?2,?3,?4,?5,?6)",
        params![id, auth.user.id, name, key, data.sign_count, chrono::Utc::now().to_rfc3339()],
    )?;
    roles::audit(&tx, &auth.user.id, "passkey.added", &auth.user.id)?;
    tx.commit()?;
    Ok(Json(json!({ "id": id, "name": name })))
}

pub(super) async fn remove(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    let auth = state.auth(&headers)?;
    let mut db = lock(&state.0.db);
    let tx = db.transaction()?;
    account_safety::require_confirmation(&tx, &auth)?;
    if tx.execute("DELETE FROM passkeys WHERE id=?1 AND user_id=?2", params![id, auth.user.id])? == 0 {
        return Err(missing());
    }
    roles::audit(&tx, &auth.user.id, "passkey.removed", &auth.user.id)?;
    tx.commit()?;
    Ok(StatusCode::NO_CONTENT)
}

/// Challenge for confirming it's you with a passkey instead of the password.
pub(super) async fn confirm_options(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let auth = state.auth(&headers)?;
    let db = lock(&state.0.db);
    let allow = credential_ids(&db, &auth.user.id)?;
    if allow.is_empty() {
        return Err(bad("You have no passkeys on this community yet"));
    }
    let challenge = issue(Purpose::Confirm {
        user: auth.user.id.clone(),
        session: auth.token_hash.clone(),
    })?;
    let mut value = options(&db, challenge)?;
    value["allow"] = json!(allow);
    Ok(Json(value))
}

/// Challenge for signing in. Windows lists the community's passkeys itself.
pub(super) async fn sign_in_options(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let challenge = issue(Purpose::SignIn)?;
    Ok(Json(options(&lock(&state.0.db), challenge)?))
}

/// Verifies an assertion for its purpose and returns the account it proves.
/// Updates the passkey's counter and last use inside the caller's transaction.
fn verify(db: &Connection, input: &Assertion, expected: impl Fn(&Purpose) -> bool) -> ApiResult<String> {
    let client = decode(&input.client_data_json)?;
    let raw = decode(&input.authenticator_data)?;
    let signature = decode(&input.signature)?;
    let rp_id = rp_id(db)?;
    let challenge = client_data(&client, "webauthn.get", &rp_id).ok_or_else(invalid)?;
    let purpose = take(&challenge).ok_or_else(invalid)?;
    if !expected(&purpose) {
        return Err(invalid());
    }
    let (user, key, stored): (String, Vec<u8>, u32) = db
        .query_row(
            "SELECT user_id,public_key,sign_count FROM passkeys WHERE id=?1",
            [&input.credential_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?
        .ok_or_else(invalid)?;
    if let Some(handle) = &input.user_handle {
        if decode(handle)? != user.as_bytes() {
            return Err(invalid());
        }
    }
    let data = auth_data(&raw, &rp_id).ok_or_else(invalid)?;
    let _ = data.flags;
    let key = VerifyingKey::from_sec1_bytes(&key).map_err(|_| invalid())?;
    let signature = Signature::from_der(&signature).map_err(|_| invalid())?;
    let signed = [raw.as_slice(), Sha256::digest(&client).as_slice()].concat();
    key.verify(&signed, &signature).map_err(|_| invalid())?;
    // A counter that doesn't move forward suggests a cloned key. Windows Hello
    // keeps it at 0, which is allowed.
    if (stored > 0 || data.sign_count > 0) && data.sign_count <= stored {
        return Err(invalid());
    }
    db.execute(
        "UPDATE passkeys SET sign_count=?2,last_used_at=?3 WHERE id=?1",
        params![input.credential_id, data.sign_count, chrono::Utc::now().to_rfc3339()],
    )?;
    Ok(user)
}

/// Used by `/api/account/confirm` when the app sends a passkey.
pub(super) fn confirm_with(db: &Connection, auth: &Auth, input: &Assertion) -> ApiResult<()> {
    let user = verify(db, input, |purpose| {
        *purpose
            == Purpose::Confirm {
                user: auth.user.id.clone(),
                session: auth.token_hash.clone(),
            }
    })?;
    if user != auth.user.id {
        return Err(invalid());
    }
    Ok(())
}

/// `POST /api/login/passkey`: a new session from a passkey alone. It counts
/// as both factors, so the authenticator code isn't asked for.
pub(super) async fn sign_in(
    State(state): State<AppState>,
    Json(input): Json<Assertion>,
) -> ApiResult<Json<Session>> {
    let mut db = lock(&state.0.db);
    let tx = db.transaction()?;
    let user = verify(&tx, &input, |purpose| *purpose == Purpose::SignIn)?;
    let status: Option<String> = tx
        .query_row("SELECT status FROM membership WHERE user_id=?1", [&user], |r| r.get(0))
        .optional()?;
    // Removed members rejoin with their password and a new invite.
    if status.as_deref() != Some("active") {
        return Err(forbidden());
    }
    let user = get_user(&tx, &user)?;
    let session = new_session(&tx, &state.0.seal, user)?;
    tx.commit()?;
    Ok(Json(session))
}

#[cfg(test)]
mod tests;
