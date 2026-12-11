// SPDX-License-Identifier: AGPL-3.0-or-later
//! A strict JSON merge patch for settings.
//!
//! Like RFC 7396, an object in the patch merges into the object in the target
//! and any other value replaces it. Unlike RFC 7396, a key must already exist
//! in the target (settings are serialized with every field), so a typo in the
//! page is an error instead of a silently ignored key, and `null` sets the
//! value to `null` instead of deleting it (Relay's settings use `null` for
//! "system default", for example the input device).

use super::envelope::ApiError;
use serde_json::Value;

/// Merges `patch` into `target`. `read_only` names dotted paths the page may
/// not change. On error `target` is left unchanged.
pub fn apply(target: &mut Value, patch: &Value, read_only: &[&str]) -> Result<(), ApiError> {
    let mut next = target.clone();
    merge(&mut next, patch, "", read_only)?;
    *target = next;
    Ok(())
}

fn merge(target: &mut Value, patch: &Value, path: &str, read_only: &[&str]) -> Result<(), ApiError> {
    let Value::Object(changes) = patch else {
        return Err(ApiError::bad_request("A settings change must be an object."));
    };
    let Value::Object(fields) = target else {
        return Err(ApiError::field(path, "This setting cannot be changed field by field."));
    };
    for (key, change) in changes {
        let field = if path.is_empty() { key.clone() } else { format!("{path}.{key}") };
        if read_only.contains(&field.as_str()) {
            return Err(ApiError::field(field, "This setting cannot be changed here."));
        }
        let Some(current) = fields.get_mut(key) else {
            return Err(ApiError::field(field, "There is no such setting."));
        };
        match (current, change) {
            (current @ Value::Object(_), change @ Value::Object(_)) => {
                merge(current, change, &field, read_only)?
            }
            (current, change) => {
                if !same_kind(current, change) {
                    return Err(ApiError::field(field, "This value has the wrong type."));
                }
                *current = change.clone();
            }
        }
    }
    Ok(())
}

/// A value may change, but not change kind: a number stays a number and a
/// list a list. `null` is accepted for anything that is `null` or a string
/// now, because optional choices such as devices are stored that way.
fn same_kind(current: &Value, change: &Value) -> bool {
    match (current, change) {
        (Value::Null, Value::Null | Value::String(_)) => true,
        (Value::String(_), Value::Null) => true,
        (Value::Bool(_), Value::Bool(_)) => true,
        (Value::Number(_), Value::Number(_)) => true,
        (Value::String(_), Value::String(_)) => true,
        (Value::Array(_), Value::Array(_)) => true,
        (Value::Object(_), Value::Object(_)) => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::relay_host::envelope::ErrorCode;
    use serde_json::json;

    fn target() -> Value {
        json!({
            "input_device": null,
            "bitrate_kbps": 96,
            "noise_suppression": true,
            "voice_chain": {"preset": "natural", "eq": {"low_db": 0.0}},
            "removed_noise_model": null,
            "peer_list": ["a"],
        })
    }

    #[test]
    fn merges_nested_values_and_keeps_the_rest() {
        let mut t = target();
        apply(&mut t, &json!({"bitrate_kbps": 64, "voice_chain": {"eq": {"low_db": 2.5}}}), &[]).unwrap();
        assert_eq!(t["bitrate_kbps"], 64);
        assert_eq!(t["voice_chain"]["eq"]["low_db"], 2.5);
        assert_eq!(t["voice_chain"]["preset"], "natural");
        assert_eq!(t["noise_suppression"], true);
    }

    #[test]
    fn null_and_strings_swap_for_optional_choices() {
        let mut t = target();
        apply(&mut t, &json!({"input_device": "USB Mic"}), &[]).unwrap();
        assert_eq!(t["input_device"], "USB Mic");
        apply(&mut t, &json!({"input_device": null}), &[]).unwrap();
        assert_eq!(t["input_device"], Value::Null);
    }

    #[test]
    fn unknown_keys_wrong_kinds_and_read_only_fields_are_refused_whole() {
        let original = target();
        for (patch, field) in [
            (json!({"bitrate": 64}), "bitrate"),
            (json!({"voice_chain": {"eq": {"mid_db": 1}}}), "voice_chain.eq.mid_db"),
            (json!({"noise_suppression": "yes"}), "noise_suppression"),
            (json!({"bitrate_kbps": null}), "bitrate_kbps"),
            (json!({"voice_chain": "loud"}), "voice_chain"),
            (json!({"removed_noise_model": "x"}), "removed_noise_model"),
        ] {
            let mut t = original.clone();
            // The first change is valid; the refusal must still undo it.
            let mut both = json!({"bitrate_kbps": 32});
            both.as_object_mut().unwrap().extend(patch.as_object().unwrap().clone());
            let error = apply(&mut t, &both, &["removed_noise_model"]).unwrap_err();
            assert_eq!(error.code, ErrorCode::BadRequest, "{patch}");
            assert_eq!(error.field.as_deref(), Some(field), "{patch}");
            assert_eq!(t, original, "{patch}");
        }
    }

    #[test]
    fn a_patch_must_be_an_object() {
        let mut t = target();
        assert!(apply(&mut t, &json!([1]), &[]).is_err());
    }
}
