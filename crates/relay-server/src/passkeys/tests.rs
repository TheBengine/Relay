use super::*;
use crate::tests::{confirm_sessions, new_invite, request, signup};
use p256::ecdsa::{signature::Signer, SigningKey};
use serde_json::json;

/// A software stand-in for Windows Hello, enough to exercise the server.
struct Authenticator {
    key: SigningKey,
    id: Vec<u8>,
    count: u32,
}

fn cbor_head(major: u8, value: u64, out: &mut Vec<u8>) {
    let m = major << 5;
    match value {
        0..=23 => out.push(m | value as u8),
        24..=0xff => out.extend([m | 24, value as u8]),
        _ => {
            out.push(m | 25);
            out.extend((value as u16).to_be_bytes());
        }
    }
}
fn cbor_int(value: i64, out: &mut Vec<u8>) {
    if value >= 0 {
        cbor_head(0, value as u64, out)
    } else {
        cbor_head(1, (-1 - value) as u64, out)
    }
}
fn cbor_bytes(value: &[u8], out: &mut Vec<u8>) {
    cbor_head(2, value.len() as u64, out);
    out.extend(value);
}
fn cbor_text(value: &str, out: &mut Vec<u8>) {
    cbor_head(3, value.len() as u64, out);
    out.extend(value.as_bytes());
}

impl Authenticator {
    fn new(id: &[u8]) -> Self {
        Self {
            key: SigningKey::random(&mut OsRng),
            id: id.to_vec(),
            count: 0,
        }
    }
    fn credential_id(&self) -> String {
        URL_SAFE_NO_PAD.encode(&self.id)
    }
    fn cose_key(&self) -> Vec<u8> {
        let point = self.key.verifying_key().to_encoded_point(false);
        let mut out = vec![];
        cbor_head(5, 5, &mut out);
        cbor_int(1, &mut out);
        cbor_int(2, &mut out);
        cbor_int(3, &mut out);
        cbor_int(ES256, &mut out);
        cbor_int(-1, &mut out);
        cbor_int(1, &mut out);
        cbor_int(-2, &mut out);
        cbor_bytes(point.x().unwrap(), &mut out);
        cbor_int(-3, &mut out);
        cbor_bytes(point.y().unwrap(), &mut out);
        out
    }
    fn client(kind: &str, challenge: &str, rp_id: &str) -> Vec<u8> {
        json!({"type":kind,"challenge":challenge,"origin":format!("relay://{rp_id}")})
            .to_string()
            .into_bytes()
    }
    fn create(&self, options: &Value) -> Value {
        let rp_id = options["rp_id"].as_str().unwrap();
        let mut data = Sha256::digest(rp_id.as_bytes()).to_vec();
        data.push(FLAG_USER_PRESENT | FLAG_USER_VERIFIED | FLAG_ATTESTED);
        data.extend(0u32.to_be_bytes());
        data.extend([0u8; 16]);
        data.extend((self.id.len() as u16).to_be_bytes());
        data.extend(&self.id);
        data.extend(self.cose_key());
        let mut object = vec![];
        cbor_head(5, 3, &mut object);
        cbor_text("fmt", &mut object);
        cbor_text("none", &mut object);
        cbor_text("attStmt", &mut object);
        cbor_head(5, 0, &mut object);
        cbor_text("authData", &mut object);
        cbor_bytes(&data, &mut object);
        let client = Self::client("webauthn.create", options["challenge"].as_str().unwrap(), rp_id);
        json!({
            "name": "Desk PC",
            "client_data_json": URL_SAFE_NO_PAD.encode(client),
            "attestation_object": URL_SAFE_NO_PAD.encode(object),
        })
    }
    fn get_with(&mut self, options: &Value, flags: u8, origin_rp: Option<&str>) -> Value {
        let rp_id = options["rp_id"].as_str().unwrap();
        self.count += 1;
        let mut data = Sha256::digest(rp_id.as_bytes()).to_vec();
        data.push(flags);
        data.extend(self.count.to_be_bytes());
        let client = Self::client(
            "webauthn.get",
            options["challenge"].as_str().unwrap(),
            origin_rp.unwrap_or(rp_id),
        );
        let signed = [data.as_slice(), Sha256::digest(&client).as_slice()].concat();
        let signature: Signature = self.key.sign(&signed);
        json!({
            "credential_id": self.credential_id(),
            "client_data_json": URL_SAFE_NO_PAD.encode(client),
            "authenticator_data": URL_SAFE_NO_PAD.encode(data),
            "signature": URL_SAFE_NO_PAD.encode(signature.to_der().as_bytes()),
        })
    }
    fn get(&mut self, options: &Value) -> Value {
        self.get_with(options, FLAG_USER_PRESENT | FLAG_USER_VERIFIED, None)
    }
}

async fn sign_in_options(app: &Router, state: &AppState) -> Value {
    // These tests sign in more often than the per-minute limit allows.
    lock(&state.0.auth_rates).clear();
    let (status, options) = request(app, "POST", "/api/passkeys/sign-in/options", None, Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{options}");
    options
}

#[tokio::test]
async fn register_sign_in_confirm_and_remove_a_passkey() {
    let temp = tempfile::tempdir().unwrap();
    let state = AppState::open(temp.path(), "passkeys", 0).unwrap();
    let app = router(state.clone());
    let admin = signup(&app, "Admin", "").await;
    let mut device = Authenticator::new(b"credential-one");

    // Adding a passkey asks to confirm it's you first.
    let (status, failure) = request(&app, "POST", "/api/passkeys/register/options", Some(&admin.token), Value::Null).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(failure["code"], "confirmation_required");
    confirm_sessions(&state);
    let (status, options) = request(&app, "POST", "/api/passkeys/register/options", Some(&admin.token), Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{options}");
    let rp_id = options["rp_id"].as_str().unwrap().to_owned();
    assert!(rp_id.starts_with("relay-") && rp_id.len() == 22);
    assert_eq!(options["user"]["name"], "Admin");
    let registration = device.create(&options);
    let (status, added) = request(&app, "POST", "/api/passkeys/register", Some(&admin.token), registration.clone()).await;
    assert_eq!(status, StatusCode::OK, "{added}");
    assert_eq!(added["id"], device.credential_id());
    // The challenge can't be used again.
    assert_eq!(
        request(&app, "POST", "/api/passkeys/register", Some(&admin.token), registration).await.0,
        StatusCode::UNAUTHORIZED
    );
    let listed = request(&app, "GET", "/api/passkeys", Some(&admin.token), Value::Null).await.1;
    assert_eq!(listed["passkeys"][0]["name"], "Desk PC");
    assert_eq!(listed["rp_id"], rp_id.as_str());

    // Sign in with the passkey alone.
    let options = sign_in_options(&app, &state).await;
    let (status, session) = request(&app, "POST", "/api/login/passkey", None, device.get(&options)).await;
    assert_eq!(status, StatusCode::OK, "{session}");
    let session: Session = serde_json::from_value(session).unwrap();
    assert_eq!(session.user.id, admin.user.id);
    assert_eq!(
        request(&app, "GET", "/api/bootstrap", Some(&session.token), Value::Null).await.0,
        StatusCode::OK
    );

    // Confirm it's you with the passkey on the new session, then a gated action works.
    assert_eq!(
        request(&app, "POST", "/api/password/recovery-code", Some(&session.token), Value::Null).await.0,
        StatusCode::FORBIDDEN
    );
    let (status, options) = request(&app, "POST", "/api/passkeys/confirm/options", Some(&session.token), Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{options}");
    assert_eq!(options["allow"][0], device.credential_id());
    let (status, confirmed) = request(
        &app,
        "POST",
        "/api/account/confirm",
        Some(&session.token),
        json!({"passkey": device.get(&options)}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{confirmed}");
    assert_eq!(
        request(&app, "POST", "/api/password/recovery-code", Some(&session.token), Value::Null).await.0,
        StatusCode::OK
    );
    // A confirmation challenge belongs to its session: another can't use it.
    let (_, options) = request(&app, "POST", "/api/passkeys/confirm/options", Some(&session.token), Value::Null).await;
    assert_eq!(
        request(&app, "POST", "/api/account/confirm", Some(&admin.token), json!({"passkey": device.get(&options)}))
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );

    // Removing it needs confirmation; afterwards it no longer signs in.
    let path = format!("/api/passkeys/{}", device.credential_id());
    lock(&state.0.db).execute("UPDATE sessions SET confirmed_until=0", []).unwrap();
    assert_eq!(request(&app, "DELETE", &path, Some(&admin.token), Value::Null).await.0, StatusCode::FORBIDDEN);
    confirm_sessions(&state);
    assert_eq!(request(&app, "DELETE", &path, Some(&admin.token), Value::Null).await.0, StatusCode::NO_CONTENT);
    let options = sign_in_options(&app, &state).await;
    assert_eq!(
        request(&app, "POST", "/api/login/passkey", None, device.get(&options)).await.0,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn forged_or_careless_assertions_are_refused() {
    let temp = tempfile::tempdir().unwrap();
    let state = AppState::open(temp.path(), "passkey-checks", 0).unwrap();
    let app = router(state.clone());
    let admin = signup(&app, "Admin", "").await;
    let member = signup(&app, "Member", &new_invite(&app, &admin).await).await;
    let mut device = Authenticator::new(b"credential-two");
    confirm_sessions(&state);
    let (_, options) = request(&app, "POST", "/api/passkeys/register/options", Some(&member.token), Value::Null).await;
    assert_eq!(
        request(&app, "POST", "/api/passkeys/register", Some(&member.token), device.create(&options)).await.0,
        StatusCode::OK
    );
    let sign_in = |body: Value| {
        let app = app.clone();
        async move { request(&app, "POST", "/api/login/passkey", None, body).await.0 }
    };

    // No user verification (PIN, face or finger) means no sign-in.
    let options = sign_in_options(&app, &state).await;
    assert_eq!(sign_in(device.get_with(&options, FLAG_USER_PRESENT, None)).await, StatusCode::UNAUTHORIZED);
    // Another app's origin.
    let options = sign_in_options(&app, &state).await;
    assert_eq!(sign_in(device.get_with(&options, 0x05, Some("relay-elsewhere"))).await, StatusCode::UNAUTHORIZED);
    // A different key claiming this passkey's ID.
    let mut impostor = Authenticator::new(b"credential-two");
    let options = sign_in_options(&app, &state).await;
    assert_eq!(sign_in(impostor.get(&options)).await, StatusCode::UNAUTHORIZED);
    // A made-up challenge.
    let forged = json!({"challenge":"AAAA","rp_id":options["rp_id"]});
    assert_eq!(sign_in(device.get(&forged)).await, StatusCode::UNAUTHORIZED);
    // A replayed answer, and a counter that went backwards.
    let options = sign_in_options(&app, &state).await;
    let answer = device.get(&options);
    assert_eq!(sign_in(answer.clone()).await, StatusCode::OK);
    assert_eq!(sign_in(answer).await, StatusCode::UNAUTHORIZED);
    device.count = 0;
    let options = sign_in_options(&app, &state).await;
    assert_eq!(sign_in(device.get(&options)).await, StatusCode::UNAUTHORIZED);
    // Banned members can't sign in with a passkey either.
    lock(&state.0.db)
        .execute("UPDATE membership SET status='banned' WHERE user_id=?1", [&member.user.id])
        .unwrap();
    device.count = 100;
    let options = sign_in_options(&app, &state).await;
    assert_eq!(sign_in(device.get(&options)).await, StatusCode::FORBIDDEN);
}

#[test]
fn cbor_reader_refuses_truncated_and_oversized_items() {
    assert_eq!(Reader::new(&[0x18, 0x64]).item(0), Some(Cbor::Int(100)));
    assert_eq!(Reader::new(&[0x20]).item(0), Some(Cbor::Int(-1)));
    // A byte string that claims more than is there.
    assert_eq!(Reader::new(&[0x5a, 0xff, 0xff, 0xff, 0xff, 1]).item(0), None);
    // An array that claims a billion items.
    assert_eq!(Reader::new(&[0x9a, 0x40, 0, 0, 0]).item(0), None);
    // Indefinite lengths aren't used by WebAuthn.
    assert_eq!(Reader::new(&[0x5f, 0x41, 1, 0xff]).item(0), None);
    // Deep nesting stops.
    assert_eq!(Reader::new(&[0x81; 20]).item(0), None);
}
