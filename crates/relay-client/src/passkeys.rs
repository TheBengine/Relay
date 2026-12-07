//! Passkeys through Windows Hello (`webauthn.dll`). The server sends the
//! challenge, relying-party ID and origin; this module asks Windows to create
//! or use a passkey and returns the fields the server checks, base64url.
//! Only ES256 keys are requested, with user verification required, so a
//! passkey always means the person's PIN, face or fingerprint was checked.
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde_json::{json, Value};

/// The client data the app signs over, as WebAuthn defines it.
pub(crate) fn client_data(kind: &str, options: &Value) -> Result<Vec<u8>, String> {
    let challenge = options["challenge"].as_str().ok_or("The server sent no passkey challenge.")?;
    let origin = options["origin"].as_str().ok_or("The server sent no passkey origin.")?;
    Ok(json!({"type": kind, "challenge": challenge, "origin": origin, "crossOrigin": false})
        .to_string()
        .into_bytes())
}

fn ids(options: &Value, field: &str) -> Vec<Vec<u8>> {
    options[field]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(Value::as_str)
                .filter_map(|id| URL_SAFE_NO_PAD.decode(id).ok())
                .take(16)
                .collect()
        })
        .unwrap_or_default()
}

/// Whether this PC can use passkeys at all.
pub(crate) fn available() -> bool {
    imp::available()
}

/// Create a passkey for the signed-in account. Returns the registration body
/// for `/api/passkeys/register`, without its name.
pub(crate) fn create(options: &Value) -> Result<Value, String> {
    let client = client_data("webauthn.create", options)?;
    let attestation = imp::create(options, &client, &ids(options, "exclude"))?;
    Ok(json!({
        "client_data_json": URL_SAFE_NO_PAD.encode(&client),
        "attestation_object": URL_SAFE_NO_PAD.encode(attestation),
    }))
}

/// Sign the server's challenge with a passkey. `allow` limits Windows to the
/// account's passkeys; for sign-in it is empty and Windows lists them all.
pub(crate) fn get(options: &Value) -> Result<Value, String> {
    let client = client_data("webauthn.get", options)?;
    let signed = imp::get(options, &client, &ids(options, "allow"))?;
    let mut value = json!({
        "credential_id": URL_SAFE_NO_PAD.encode(&signed.credential_id),
        "client_data_json": URL_SAFE_NO_PAD.encode(&client),
        "authenticator_data": URL_SAFE_NO_PAD.encode(&signed.authenticator_data),
        "signature": URL_SAFE_NO_PAD.encode(&signed.signature),
    });
    if !signed.user_handle.is_empty() {
        value["user_handle"] = json!(URL_SAFE_NO_PAD.encode(&signed.user_handle));
    }
    Ok(value)
}

struct Signed {
    credential_id: Vec<u8>,
    authenticator_data: Vec<u8>,
    signature: Vec<u8>,
    user_handle: Vec<u8>,
}

#[cfg(windows)]
mod imp {
    use super::Signed;
    use serde_json::Value;
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Foundation::{BOOL, HWND};
    use windows::Win32::Networking::WindowsWebServices::*;
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

    pub(super) fn available() -> bool {
        // Version 1 shipped with Windows 10 1903; Relay supports newer only.
        unsafe { WebAuthNGetApiVersionNumber() >= WEBAUTHN_API_VERSION_1 }
    }

    fn text(options: &Value, field: &str) -> Result<HSTRING, String> {
        options[field]
            .as_str()
            .filter(|v| !v.is_empty() && v.len() <= 256)
            .map(HSTRING::from)
            .ok_or_else(|| format!("The server sent no passkey {field}."))
    }

    fn failed(error: windows::core::Error) -> String {
        // NotAllowedError covers both "cancelled" and "timed out".
        let name = unsafe { WebAuthNGetErrorName(error.code()).to_string().unwrap_or_default() };
        match name.as_str() {
            "NotAllowedError" => "The passkey request was cancelled or timed out.".into(),
            "InvalidStateError" => "This PC already has a passkey for your account here.".into(),
            "NotSupportedError" => "This PC can't create that kind of passkey.".into(),
            _ => format!("Windows Hello couldn't complete the passkey request ({name})."),
        }
    }

    fn credentials(list: &mut [Vec<u8>]) -> Vec<WEBAUTHN_CREDENTIAL> {
        list.iter_mut()
            .map(|id| WEBAUTHN_CREDENTIAL {
                dwVersion: WEBAUTHN_CREDENTIAL_CURRENT_VERSION,
                cbId: id.len() as u32,
                pbId: id.as_mut_ptr(),
                pwszCredentialType: WEBAUTHN_CREDENTIAL_TYPE_PUBLIC_KEY,
            })
            .collect()
    }

    unsafe fn copy(pointer: *const u8, length: u32) -> Vec<u8> {
        if pointer.is_null() || length == 0 {
            return Vec::new();
        }
        std::slice::from_raw_parts(pointer, length as usize).to_vec()
    }

    fn timeout(options: &Value) -> u32 {
        options["timeout_ms"].as_u64().unwrap_or(120_000).min(300_000) as u32
    }

    pub(super) fn create(options: &Value, client: &[u8], exclude: &[Vec<u8>]) -> Result<Vec<u8>, String> {
        let rp_id = text(options, "rp_id")?;
        let rp_name = text(options, "rp_name")?;
        let user = &options["user"];
        let mut user_id = base64::Engine::decode(
            &base64::engine::general_purpose::URL_SAFE_NO_PAD,
            user["id"].as_str().unwrap_or_default(),
        )
        .map_err(|_| "The server sent an invalid passkey account.")?;
        if user_id.is_empty() || user_id.len() > 64 {
            return Err("The server sent an invalid passkey account.".into());
        }
        let user_name = text(user, "name")?;
        let display_name = text(user, "display_name")?;
        let mut client = client.to_vec();
        let mut exclude = exclude.to_vec();
        let mut exclude_list = credentials(&mut exclude);
        let rp = WEBAUTHN_RP_ENTITY_INFORMATION {
            dwVersion: WEBAUTHN_RP_ENTITY_INFORMATION_CURRENT_VERSION,
            pwszId: PCWSTR(rp_id.as_ptr()),
            pwszName: PCWSTR(rp_name.as_ptr()),
            pwszIcon: PCWSTR::null(),
        };
        let account = WEBAUTHN_USER_ENTITY_INFORMATION {
            dwVersion: WEBAUTHN_USER_ENTITY_INFORMATION_CURRENT_VERSION,
            cbId: user_id.len() as u32,
            pbId: user_id.as_mut_ptr(),
            pwszName: PCWSTR(user_name.as_ptr()),
            pwszIcon: PCWSTR::null(),
            pwszDisplayName: PCWSTR(display_name.as_ptr()),
        };
        let mut parameter = WEBAUTHN_COSE_CREDENTIAL_PARAMETER {
            dwVersion: WEBAUTHN_COSE_CREDENTIAL_PARAMETER_CURRENT_VERSION,
            pwszCredentialType: WEBAUTHN_CREDENTIAL_TYPE_PUBLIC_KEY,
            lAlg: WEBAUTHN_COSE_ALGORITHM_ECDSA_P256_WITH_SHA256,
        };
        let parameters = WEBAUTHN_COSE_CREDENTIAL_PARAMETERS {
            cCredentialParameters: 1,
            pCredentialParameters: &mut parameter,
        };
        let client_data = WEBAUTHN_CLIENT_DATA {
            dwVersion: WEBAUTHN_CLIENT_DATA_CURRENT_VERSION,
            cbClientDataJSON: client.len() as u32,
            pbClientDataJSON: client.as_mut_ptr(),
            pwszHashAlgId: WEBAUTHN_HASH_ALGORITHM_SHA_256,
        };
        // Version 1 fields only, so older Windows 10 builds accept it.
        let mut settings: WEBAUTHN_AUTHENTICATOR_MAKE_CREDENTIAL_OPTIONS = unsafe { std::mem::zeroed() };
        settings.dwVersion = WEBAUTHN_AUTHENTICATOR_MAKE_CREDENTIAL_OPTIONS_VERSION_1;
        settings.dwTimeoutMilliseconds = timeout(options);
        settings.CredentialList = WEBAUTHN_CREDENTIALS {
            cCredentials: exclude_list.len() as u32,
            pCredentials: exclude_list.as_mut_ptr(),
        };
        settings.dwAuthenticatorAttachment = WEBAUTHN_AUTHENTICATOR_ATTACHMENT_ANY;
        // A discoverable passkey, so it can sign in without typing a name.
        settings.bRequireResidentKey = BOOL(1);
        settings.dwUserVerificationRequirement = WEBAUTHN_USER_VERIFICATION_REQUIREMENT_REQUIRED;
        settings.dwAttestationConveyancePreference = WEBAUTHN_ATTESTATION_CONVEYANCE_PREFERENCE_NONE;
        unsafe {
            let window: HWND = GetForegroundWindow();
            let result = WebAuthNAuthenticatorMakeCredential(
                window,
                &rp,
                &account,
                &parameters,
                &client_data,
                Some(&settings),
            )
            .map_err(failed)?;
            if result.is_null() {
                return Err("Windows Hello returned no passkey.".into());
            }
            let object = copy((*result).pbAttestationObject, (*result).cbAttestationObject);
            WebAuthNFreeCredentialAttestation(Some(result));
            if object.is_empty() {
                return Err("Windows Hello returned no passkey.".into());
            }
            Ok(object)
        }
    }

    pub(super) fn get(options: &Value, client: &[u8], allow: &[Vec<u8>]) -> Result<Signed, String> {
        let rp_id = text(options, "rp_id")?;
        let mut client = client.to_vec();
        let mut allow = allow.to_vec();
        let mut allow_list = credentials(&mut allow);
        let client_data = WEBAUTHN_CLIENT_DATA {
            dwVersion: WEBAUTHN_CLIENT_DATA_CURRENT_VERSION,
            cbClientDataJSON: client.len() as u32,
            pbClientDataJSON: client.as_mut_ptr(),
            pwszHashAlgId: WEBAUTHN_HASH_ALGORITHM_SHA_256,
        };
        let mut settings: WEBAUTHN_AUTHENTICATOR_GET_ASSERTION_OPTIONS = unsafe { std::mem::zeroed() };
        settings.dwVersion = WEBAUTHN_AUTHENTICATOR_GET_ASSERTION_OPTIONS_VERSION_1;
        settings.dwTimeoutMilliseconds = timeout(options);
        settings.CredentialList = WEBAUTHN_CREDENTIALS {
            cCredentials: allow_list.len() as u32,
            pCredentials: allow_list.as_mut_ptr(),
        };
        settings.dwAuthenticatorAttachment = WEBAUTHN_AUTHENTICATOR_ATTACHMENT_ANY;
        settings.dwUserVerificationRequirement = WEBAUTHN_USER_VERIFICATION_REQUIREMENT_REQUIRED;
        unsafe {
            let window: HWND = GetForegroundWindow();
            let result = WebAuthNAuthenticatorGetAssertion(
                window,
                PCWSTR(rp_id.as_ptr()),
                &client_data,
                Some(&settings),
            )
            .map_err(failed)?;
            if result.is_null() {
                return Err("Windows Hello returned no passkey signature.".into());
            }
            let r = &*result;
            let signed = Signed {
                credential_id: copy(r.Credential.pbId, r.Credential.cbId),
                authenticator_data: copy(r.pbAuthenticatorData, r.cbAuthenticatorData),
                signature: copy(r.pbSignature, r.cbSignature),
                user_handle: if r.dwVersion >= WEBAUTHN_ASSERTION_VERSION_1 {
                    copy(r.pbUserId, r.cbUserId)
                } else {
                    Vec::new()
                },
            };
            WebAuthNFreeAssertion(result);
            if signed.credential_id.is_empty() || signed.signature.is_empty() {
                return Err("Windows Hello returned no passkey signature.".into());
            }
            Ok(signed)
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::Signed;
    use serde_json::Value;
    const UNAVAILABLE: &str = "Passkeys need Windows Hello.";
    pub(super) fn available() -> bool {
        false
    }
    pub(super) fn create(_: &Value, _: &[u8], _: &[Vec<u8>]) -> Result<Vec<u8>, String> {
        Err(UNAVAILABLE.into())
    }
    pub(super) fn get(_: &Value, _: &[u8], _: &[Vec<u8>]) -> Result<Signed, String> {
        Err(UNAVAILABLE.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_data_carries_the_servers_challenge_and_origin() {
        let options = json!({"challenge":"abc","origin":"relay://relay-0011","rp_id":"relay-0011"});
        let data: Value = serde_json::from_slice(&client_data("webauthn.get", &options).unwrap()).unwrap();
        assert_eq!(data["type"], "webauthn.get");
        assert_eq!(data["challenge"], "abc");
        assert_eq!(data["origin"], "relay://relay-0011");
        assert!(client_data("webauthn.get", &json!({})).is_err());
        let allow = json!({"allow":[URL_SAFE_NO_PAD.encode(b"one"), "!!", URL_SAFE_NO_PAD.encode(b"two")]});
        assert_eq!(ids(&allow, "allow"), vec![b"one".to_vec(), b"two".to_vec()]);
    }
}
