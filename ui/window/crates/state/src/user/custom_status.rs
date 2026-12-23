// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/CustomStatus.ts

use base::unicode_emojis::unicode_emojis;
use base::wire::{self, Field, When};
use base::{Id, Str};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CustomStatus {
    pub text: Option<Str>,
    pub expires_at: Option<f64>,
    pub emoji_id: Option<Id>,
    pub emoji_name: Option<Str>,
    pub emoji_animated: Option<bool>,
}

const CUSTOM_STATUS_TEXT_LIMIT: usize = 128;

fn trim_to_non_empty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|text| !text.is_empty())
}

pub fn is_custom_status_expired(status: Option<&CustomStatus>, reference_time: f64) -> bool {
    status.and_then(|status| status.expires_at).is_some_and(|at| at <= reference_time)
}

pub fn normalize_custom_status(status: Option<&CustomStatus>) -> Option<CustomStatus> {
    let status = status?;
    let text = trim_to_non_empty(status.text.as_deref()).map(|text| base::text::utf16_truncate(text, CUSTOM_STATUS_TEXT_LIMIT).to_owned().into());
    let emoji_name = trim_to_non_empty(status.emoji_name.as_deref()).map(|name| match status.emoji_id {
        Some(_) => name.to_owned().into(),
        None => unicode_emojis().normalize_name_to_surrogate(name).into(),
    });
    if text.is_none() && status.emoji_id.is_none() && emoji_name.is_none() {
        return None;
    }
    let normalized = CustomStatus { text, emoji_name, ..status.clone() };
    (!is_custom_status_expired(Some(&normalized), base::time::now())).then_some(normalized)
}

/// As it goes out with one's own presence, and as the settings keep it.
pub fn to_gateway_custom_status(status: Option<&CustomStatus>) -> Option<wire::CustomStatus> {
    let status = status?;
    Some(wire::CustomStatus {
        text: status.text.clone().into(),
        expires_at: status.expires_at.map(When::from_ms).into(),
        emoji_id: status.emoji_id.into(),
        emoji_name: status.emoji_name.clone().into(),
        emoji_animated: status.emoji_animated.map_or(Field::Absent, Field::Is),
    })
}

pub fn to_api_custom_status_payload(status: Option<&CustomStatus>) -> Option<wire::CustomStatus> {
    let normalized = normalize_custom_status(status)?;
    let mut payload = wire::CustomStatus {
        text: normalized.text.into(),
        expires_at: normalized.expires_at.map(When::from_ms).into(),
        ..Default::default()
    };
    if let Some(id) = normalized.emoji_id {
        payload.emoji_id = Field::Is(id);
    } else if let Some(name) = normalized.emoji_name {
        payload.emoji_name = Field::Is(name);
    }
    Some(payload)
}

pub fn from_gateway_custom_status(payload: Option<&wire::CustomStatus>) -> Option<CustomStatus> {
    let payload = payload?;
    normalize_custom_status(Some(&CustomStatus {
        text: payload.text.cloned(),
        expires_at: payload.expires_at.value().map(|at| at.ms()),
        emoji_id: payload.emoji_id.cloned(),
        emoji_name: payload.emoji_name.cloned(),
        emoji_animated: payload.emoji_animated.cloned(),
    }))
}

pub fn custom_status_to_key(status: Option<&CustomStatus>) -> Str {
    let Some(status) = status else { return Str::default() };
    let text = |value: &Option<Str>| value.as_deref().unwrap_or_default().to_owned();
    [
        text(&status.text),
        status.emoji_id.map(|id| id.to_string()).unwrap_or_default(),
        text(&status.emoji_name),
        status.emoji_animated.map(|animated| animated.to_string()).unwrap_or_default(),
        status.expires_at.map(|at| When::from_ms(at).iso()).unwrap_or_default(),
    ]
    .join("|")
    .into()
}

pub fn get_custom_status_text(status: Option<&CustomStatus>) -> Option<Str> {
    trim_to_non_empty(status?.text.as_deref()).map(|text| text.to_owned().into())
}

pub fn build_draft_status(text: &str, emoji_id: Option<Id>, emoji_name: Option<Str>, expires_at: Option<f64>) -> Option<CustomStatus> {
    let text = (!text.is_empty()).then(|| text.to_owned().into());
    normalize_custom_status(Some(&CustomStatus { text, emoji_id, emoji_name, expires_at, emoji_animated: None }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes() {
        let status = |text: &str, emoji: Option<&'static str>, expires_at| {
            normalize_custom_status(Some(&CustomStatus { text: Some(text.to_owned().into()), emoji_name: emoji.map(Str::from), expires_at, ..Default::default() }))
        };
        assert_eq!(status("  ", None, None), None);
        assert_eq!(status(" a ", None, Some(1.0)), None);
        assert_eq!(status(" a ", None, None).unwrap().text.as_deref(), Some("a"));
        assert_eq!(status("", Some("👍"), None).unwrap().emoji_name.as_deref(), Some("👍"));
        assert_eq!(status(&"x".repeat(200), None, None).unwrap().text.unwrap().len(), 128);
        let payload = to_api_custom_status_payload(status("a", None, None).as_ref()).unwrap();
        assert_eq!(serde_json::to_string(&payload).unwrap(), r#"{"text":"a","expires_at":null}"#);
        assert_eq!(custom_status_to_key(status("a", None, None).as_ref()), "a||||");
    }
}
