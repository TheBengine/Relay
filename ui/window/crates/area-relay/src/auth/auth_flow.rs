// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/auth/state/AuthFlow.ts (loginWithPassword) and commands/AuthenticationCommands.ts

use base::Id;
use host::http;
use host::session::{session, UserData};
use serde::Deserialize;
use serde_json::json;
use view::Str;

/// Agreed with the people area: only the core's open session answers it.
pub const RELAY_SESSION: &str = "\u{1}relay-session";

#[derive(Deserialize)]
struct AnsweredUser {
    username: Str,
    #[serde(default)]
    discriminator: Str,
    #[serde(default)]
    global_name: Option<Str>,
    #[serde(default)]
    email: Option<Str>,
    #[serde(default)]
    avatar: Option<Str>,
}

#[derive(Deserialize)]
struct LoginAnswer {
    #[serde(default)]
    mfa: bool,
    #[serde(default)]
    token: Option<Str>,
    #[serde(default)]
    user_id: Option<Id>,
    #[serde(default)]
    user: Option<AnsweredUser>,
}

/// Signs this page in with a login that is open in Relay's core. Answers whether it worked.
pub async fn sign_in_with_session(login: &str) -> bool {
    let body = json!({"login": login, "password": RELAY_SESSION});
    let asked = http::post("/auth/login").without_auth().header("Accept-Language", "en-GB").json(&body);
    let Ok(answer) = asked.send::<LoginAnswer>().await else { return false };
    let (false, Some(token), Some(user_id)) = (answer.mfa, answer.token, answer.user_id) else { return false };
    let user = answer.user.map(|user| UserData {
        username: user.username,
        discriminator: user.discriminator,
        global_name: user.global_name,
        email: user.email,
        avatar: user.avatar,
    });
    session().login(token, user_id, user).await.is_ok()
}
