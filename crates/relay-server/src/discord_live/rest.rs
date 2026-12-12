//! Discord REST for live announcements: plain HTTPS requests, no gateway.
use super::Payload;
use crate::AppState;
use std::time::Duration;
use zeroize::Zeroizing;

#[derive(Clone)]
pub(crate) enum Target {
    Bot {
        token: Zeroizing<String>,
        channel: u64,
        guild: u64,
    },
    Webhook {
        id: u64,
        token: Zeroizing<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Failure {
    /// The webhook, message or channel no longer exists, or the token is wrong.
    Gone,
    /// The bot lacks a permission in that channel.
    Denied,
    /// The channel is not a text channel of the configured Discord server.
    WrongChannel,
    /// Discord asks to wait this long before the next request.
    Limited(Duration),
    Unknown,
}

pub(crate) struct Rest {
    client: reqwest::Client,
    base: String,
}

const USER_AGENT: &str = concat!(
    "DiscordBot (https://github.com/TheBengine/Relay, ",
    env!("CARGO_PKG_VERSION"),
    ")"
);
const SILENT: u64 = 4 | 4096; // SUPPRESS_EMBEDS | SUPPRESS_NOTIFICATIONS
const NO_EMBEDS: u64 = 4;

fn components(p: &Payload) -> serde_json::Value {
    match &p.button {
        Some((label, url)) => serde_json::json!([{
            "type": 1,
            "components": [{"type": 2, "style": 5, "label": label, "url": url}],
        }]),
        None => serde_json::json!([]),
    }
}

fn body(p: &Payload, flags: u64) -> serde_json::Value {
    serde_json::json!({
        "content": p.text,
        "allowed_mentions": {"parse": []},
        "flags": flags,
    })
}

impl Rest {
    pub(crate) fn new(state: &AppState) -> Self {
        #[cfg(not(test))]
        let _ = state;
        let builder = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::none())
            .user_agent(USER_AGENT);
        #[cfg(test)]
        let (builder, base) = match crate::lock(&state.0.test_discord_proxy).clone() {
            Some(url) => (builder.no_proxy().timeout(Duration::from_secs(2)), url),
            None => (builder, "https://discord.com".into()),
        };
        #[cfg(not(test))]
        let base = String::from("https://discord.com");
        Self {
            client: builder.build().expect("Discord HTTP client"),
            base: format!("{base}/api/v10"),
        }
    }

    fn request(
        &self,
        method: reqwest::Method,
        path: &str,
        bot: Option<&str>,
    ) -> reqwest::RequestBuilder {
        let request = self.client.request(method, format!("{}/{path}", self.base));
        match bot {
            Some(token) => request.header("authorization", format!("Bot {token}")),
            None => request,
        }
    }

    /// Sends one request; Discord's own error text never leaves this function,
    /// because a webhook URL or a token could appear in a transport error.
    async fn send(&self, request: reqwest::RequestBuilder) -> Result<serde_json::Value, Failure> {
        let response = request.send().await.map_err(|_| Failure::Unknown)?;
        let status = response.status().as_u16();
        // Some 429s (from Discord's edge) carry only the header.
        let header_wait = response
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.trim().parse::<f64>().ok());
        let value = if status == 204 {
            serde_json::Value::Null
        } else {
            response
                .json::<serde_json::Value>()
                .await
                .unwrap_or(serde_json::Value::Null)
        };
        match status {
            200..=299 => Ok(value),
            401 | 404 => Err(Failure::Gone),
            403 => Err(Failure::Denied),
            429 => {
                let seconds = value["retry_after"]
                    .as_f64()
                    .or(header_wait)
                    .filter(|s| s.is_finite() && *s >= 0.0)
                    .unwrap_or(5.0);
                Err(Failure::Limited(Duration::from_millis(
                    (seconds.min(60.0) * 1000.0) as u64,
                )))
            }
            _ => Err(Failure::Unknown),
        }
    }

    pub(crate) async fn check(&self, t: &Target) -> Result<(), Failure> {
        match t {
            Target::Bot {
                token,
                channel,
                guild,
            } => {
                let c = self
                    .send(self.request(
                        reqwest::Method::GET,
                        &format!("channels/{channel}"),
                        Some(token),
                    ))
                    .await?;
                let right_guild = c["guild_id"].as_str() == Some(guild.to_string().as_str());
                // 0 = text, 5 = announcement.
                if right_guild && matches!(c["type"].as_u64(), Some(0 | 5)) {
                    Ok(())
                } else {
                    Err(Failure::WrongChannel)
                }
            }
            Target::Webhook { id, token } => self
                .send(self.request(
                    reqwest::Method::GET,
                    &format!("webhooks/{id}/{}", token.as_str()),
                    None,
                ))
                .await
                .map(drop),
        }
    }

    pub(crate) async fn create(
        &self,
        t: &Target,
        p: &Payload,
        nonce: &str,
    ) -> Result<u64, Failure> {
        let created = match t {
            Target::Bot { token, channel, .. } => {
                let mut b = body(p, SILENT);
                b["components"] = components(p);
                // With enforce_nonce Discord returns the first message again
                // for a retry, instead of posting a second one.
                b["nonce"] = nonce.into();
                b["enforce_nonce"] = true.into();
                self.send(
                    self.request(
                        reqwest::Method::POST,
                        &format!("channels/{channel}/messages"),
                        Some(token),
                    )
                    .json(&b),
                )
                .await?
            }
            Target::Webhook { id, token } => {
                self.send(
                    self.request(
                        reqwest::Method::POST,
                        &format!("webhooks/{id}/{}?wait=true", token.as_str()),
                        None,
                    )
                    .json(&body(p, SILENT)),
                )
                .await?
            }
        };
        created["id"]
            .as_str()
            .and_then(|id| id.parse().ok())
            .filter(|id| *id > 0)
            .ok_or(Failure::Unknown)
    }

    pub(crate) async fn edit(&self, t: &Target, message: u64, p: &Payload) -> Result<(), Failure> {
        let request = match t {
            Target::Bot { token, channel, .. } => {
                let mut b = body(p, NO_EMBEDS);
                b["components"] = components(p);
                self.request(
                    reqwest::Method::PATCH,
                    &format!("channels/{channel}/messages/{message}"),
                    Some(token),
                )
                .json(&b)
            }
            Target::Webhook { id, token } => self
                .request(
                    reqwest::Method::PATCH,
                    &format!("webhooks/{id}/{}/messages/{message}", token.as_str()),
                    None,
                )
                .json(&body(p, NO_EMBEDS)),
        };
        self.send(request).await.map(drop)
    }

    pub(crate) async fn delete(&self, t: &Target, message: u64) -> Result<(), Failure> {
        let request = match t {
            Target::Bot { token, channel, .. } => self.request(
                reqwest::Method::DELETE,
                &format!("channels/{channel}/messages/{message}"),
                Some(token),
            ),
            Target::Webhook { id, token } => self.request(
                reqwest::Method::DELETE,
                &format!("webhooks/{id}/{}/messages/{message}", token.as_str()),
                None,
            ),
        };
        match self.send(request).await {
            Ok(_) | Err(Failure::Gone) => Ok(()),
            Err(e) => Err(e),
        }
    }

    /// Sets the status line under a Discord voice channel; `None` clears it.
    pub(crate) async fn voice_status(
        &self,
        token: &str,
        channel: u64,
        text: Option<&str>,
    ) -> Result<(), Failure> {
        self.send(
            self.request(
                reqwest::Method::PUT,
                &format!("channels/{channel}/voice-status"),
                Some(token),
            )
            .json(&serde_json::json!({ "status": text })),
        )
        .await
        .map(drop)
    }
}
