//! Incoming webhooks for open communities.
//!
//! A webhook posts into one text channel under its own name. Anyone with its
//! secret address can post, so the secret is stored only as a digest, shown
//! once, and can be replaced. Webhooks are refused in protected communities:
//! their messages would be readable by the host, which protection forbids.
//! Besides a plain JSON body, the address accepts GitHub event deliveries
//! (`…/github`) and Slack-style bodies (`…/slack`, or the plain address).
use super::*;
use relay_protocol::chat_features::{
    valid_webhook_name, CreateWebhook, EditWebhook, Webhook, WebhookSecret, MAX_WEBHOOKS,
    WEBHOOK_ROLE,
};
use std::collections::HashMap;
use std::sync::OnceLock;

#[cfg(test)]
mod tests;

pub(super) const BODY_BYTES: usize = 1024 * 1024;
const POSTS_PER_MINUTE: u32 = 30;
const MAX_CONTENT_CHARS: usize = 4000;
/// Webhook accounts cannot sign in; this is not a password digest.
const NO_PASSWORD: &str = "!webhook-account-cannot-sign-in";
pub(super) const HOOK_PREFIX: &str = "/api/hooks/";

pub(super) fn migrate(tx: &Connection) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS webhooks(id TEXT PRIMARY KEY,channel_id TEXT NOT NULL REFERENCES channels(id) ON DELETE CASCADE,user_id TEXT NOT NULL UNIQUE REFERENCES users(id),name TEXT NOT NULL,token_hash TEXT NOT NULL UNIQUE,created_by TEXT NOT NULL REFERENCES users(id),created_at TEXT NOT NULL,last_used_at TEXT);
         CREATE INDEX IF NOT EXISTS webhooks_channel ON webhooks(channel_id);",
    )
}

/// Exact execute routes, which carry no bearer token.
pub(super) fn is_hook_route(path: &str, method: &axum::http::Method) -> bool {
    method == axum::http::Method::POST && path.starts_with(HOOK_PREFIX)
}

fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Webhook> {
    Ok(Webhook {
        id: r.get(0)?,
        channel_id: r.get(1)?,
        user_id: r.get(2)?,
        name: r.get(3)?,
        created_by: r.get(4)?,
        created_at: r.get(5)?,
        last_used_at: r.get(6)?,
    })
}
const COLUMNS: &str = "id,channel_id,user_id,name,created_by,created_at,last_used_at";

fn get(db: &Connection, id: &str) -> ApiResult<Webhook> {
    db.query_row(&format!("SELECT {COLUMNS} FROM webhooks WHERE id=?1"), [id], row)
        .optional()?
        .ok_or_else(missing)
}

fn require_manager(state: &AppState, db: &Connection, auth: &Auth) -> ApiResult<()> {
    if state.0.config.people {
        return Err(forbidden());
    }
    active_user(db, &auth.user.id)?;
    roles::require(db, &auth.user.id, PERMISSION_CHANNELS)
}

fn require_open(state: &AppState, db: &Connection) -> ApiResult<()> {
    if !chat_features::available(state, db)? {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "Webhooks work only in open communities, because the host must be able to read their messages",
        ));
    }
    Ok(())
}

fn target_channel(db: &Connection, channel: &str, user_id: &str) -> ApiResult<()> {
    channel_access(db, channel, user_id, READ | SEND)?;
    if get_channel(db, channel)?.kind != "text" {
        return Err(bad("Webhooks post into text channels"));
    }
    Ok(())
}

fn secret(webhook: Webhook) -> (WebhookSecret, String) {
    let token = random_token();
    let hash = token_hash(&token);
    (
        WebhookSecret {
            path: format!("{HOOK_PREFIX}{}/{token}", webhook.id),
            webhook,
            token,
        },
        hash,
    )
}

pub(super) async fn list(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Vec<Webhook>>> {
    let auth = state.auth(&headers)?;
    let db = lock(&state.0.db);
    require_manager(&state, &db, &auth)?;
    let mut q = db.prepare(&format!("SELECT {COLUMNS} FROM webhooks ORDER BY name COLLATE NOCASE,id"))?;
    let hooks = q.query_map([], row)?.collect::<Result<Vec<_>, _>>()?;
    Ok(Json(hooks))
}

pub(super) async fn create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<CreateWebhook>,
) -> ApiResult<Json<WebhookSecret>> {
    let auth = state.auth(&headers)?;
    if !valid_webhook_name(&input.name) || input.channel_id.len() > 128 {
        return Err(bad("Name the webhook with 1 to 80 characters"));
    }
    let name = input.name.trim().to_owned();
    let mut db = lock(&state.0.db);
    let tx = db.transaction()?;
    require_manager(&state, &tx, &auth)?;
    require_open(&state, &tx)?;
    target_channel(&tx, &input.channel_id, &auth.user.id)?;
    let count: usize = tx.query_row("SELECT COUNT(*) FROM webhooks", [], |r| r.get(0))?;
    if count >= MAX_WEBHOOKS {
        return Err(bad("A community can have up to 50 webhooks"));
    }
    let hook_id = id();
    let user_id = id();
    let username = format!("webhook-{}", &hook_id.replace('-', "")[..16]);
    tx.execute(
        "INSERT INTO users(id,username,password_hash,role) VALUES(?1,?2,?3,?4)",
        params![user_id, username, NO_PASSWORD, WEBHOOK_ROLE],
    )
    .map_err(|_| ApiError::new(StatusCode::CONFLICT, "Try again"))?;
    tx.execute(
        "INSERT INTO user_profiles(user_id,display_name) VALUES(?1,?2)",
        params![user_id, name],
    )?;
    let created = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let webhook = Webhook {
        id: hook_id,
        channel_id: input.channel_id,
        user_id,
        name,
        created_by: auth.user.id.clone(),
        created_at: created,
        last_used_at: None,
    };
    let (result, hash) = secret(webhook);
    let w = &result.webhook;
    tx.execute(
        "INSERT INTO webhooks(id,channel_id,user_id,name,token_hash,created_by,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7)",
        params![w.id, w.channel_id, w.user_id, w.name, hash, w.created_by, w.created_at],
    )?;
    roles::audit(&tx, &auth.user.id, "webhook.created", &w.id)?;
    tx.commit()?;
    Ok(Json(result))
}

pub(super) async fn edit(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(hook): Path<String>,
    Json(input): Json<EditWebhook>,
) -> ApiResult<Json<Webhook>> {
    let auth = state.auth(&headers)?;
    if input.name.as_deref().is_some_and(|n| !valid_webhook_name(n))
        || input.channel_id.as_ref().is_some_and(|c| c.len() > 128)
    {
        return Err(bad("Name the webhook with 1 to 80 characters"));
    }
    let result = {
        let mut db = lock(&state.0.db);
        let tx = db.transaction()?;
        require_manager(&state, &tx, &auth)?;
        let current = get(&tx, &hook)?;
        if let Some(channel) = &input.channel_id {
            target_channel(&tx, channel, &auth.user.id)?;
            tx.execute("UPDATE webhooks SET channel_id=?1 WHERE id=?2", params![channel, hook])?;
        }
        if let Some(name) = &input.name {
            let name = name.trim();
            tx.execute("UPDATE webhooks SET name=?1 WHERE id=?2", params![name, hook])?;
            tx.execute(
                "UPDATE user_profiles SET display_name=?1,version=version+1 WHERE user_id=?2",
                params![name, current.user_id],
            )?;
        }
        roles::audit(&tx, &auth.user.id, "webhook.updated", &hook)?;
        let result = get(&tx, &hook)?;
        tx.commit()?;
        result
    };
    state.notify("members", None, None, None);
    Ok(Json(result))
}

pub(super) async fn remove(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(hook): Path<String>,
) -> ApiResult<StatusCode> {
    let auth = state.auth(&headers)?;
    let mut db = lock(&state.0.db);
    let tx = db.transaction()?;
    require_manager(&state, &tx, &auth)?;
    get(&tx, &hook)?;
    // The account stays so earlier messages keep their author.
    tx.execute("DELETE FROM webhooks WHERE id=?1", [&hook])?;
    roles::audit(&tx, &auth.user.id, "webhook.deleted", &hook)?;
    tx.commit()?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn replace_token(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(hook): Path<String>,
) -> ApiResult<Json<WebhookSecret>> {
    let auth = state.auth(&headers)?;
    let mut db = lock(&state.0.db);
    let tx = db.transaction()?;
    require_manager(&state, &tx, &auth)?;
    let (result, hash) = secret(get(&tx, &hook)?);
    tx.execute("UPDATE webhooks SET token_hash=?1 WHERE id=?2", params![hash, hook])?;
    roles::audit(&tx, &auth.user.id, "webhook.secret_replaced", &hook)?;
    tx.commit()?;
    Ok(Json(result))
}

fn allow(hook: &str) -> bool {
    static RATES: OnceLock<Mutex<HashMap<String, (u64, u32)>>> = OnceLock::new();
    let mut rates = lock(RATES.get_or_init(Default::default));
    let timestamp = now_ms();
    rates.retain(|_, (start, _)| timestamp.saturating_sub(*start) < 60_000);
    if rates.len() >= 10_000 && !rates.contains_key(hook) {
        return false;
    }
    let entry = rates.entry(hook.to_owned()).or_insert((timestamp, 0));
    entry.1 += 1;
    entry.1 <= POSTS_PER_MINUTE
}

fn text(value: &serde_json::Value, path: &[&str]) -> String {
    let mut v = value;
    for key in path {
        v = &v[*key];
    }
    match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

fn first_line(value: &str, max: usize) -> String {
    let line = value.lines().next().unwrap_or("").trim();
    shorten(line, max)
}

fn shorten(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        value.to_owned()
    } else {
        let mut cut: String = value.chars().take(max.saturating_sub(1)).collect();
        cut.push('…');
        cut
    }
}

/// Turns a GitHub delivery into one message. `None` means accept quietly and post nothing.
pub(super) fn github_message(event: &str, body: &serde_json::Value) -> Option<String> {
    let repo = text(body, &["repository", "full_name"]);
    let actor = text(body, &["sender", "login"]);
    let action = text(body, &["action"]);
    match event {
        "push" => {
            let branch = text(body, &["ref"]);
            let branch = branch.strip_prefix("refs/heads/").unwrap_or(&branch).to_owned();
            let commits = body["commits"].as_array().cloned().unwrap_or_default();
            if commits.is_empty() {
                return None;
            }
            let pusher = Some(text(body, &["pusher", "name"])).filter(|p| !p.is_empty()).unwrap_or(actor);
            let mut out = format!(
                "{pusher} pushed {} {} to {branch} in {repo}",
                commits.len(),
                if commits.len() == 1 { "commit" } else { "commits" }
            );
            for commit in commits.iter().take(5) {
                let id = text(commit, &["id"]);
                out.push_str(&format!(
                    "\n• {} {}",
                    &id[..id.len().min(7)],
                    first_line(&text(commit, &["message"]), 100)
                ));
            }
            if commits.len() > 5 {
                out.push_str(&format!("\n• and {} more", commits.len() - 5));
            }
            let compare = text(body, &["compare"]);
            if !compare.is_empty() {
                out.push_str(&format!("\n{compare}"));
            }
            Some(out)
        }
        "pull_request" => {
            let pr = &body["pull_request"];
            let verb = match action.as_str() {
                "opened" => "opened",
                "reopened" => "reopened",
                "ready_for_review" => "marked ready for review",
                "closed" if pr["merged"].as_bool() == Some(true) => "merged",
                "closed" => "closed",
                _ => return None,
            };
            Some(format!(
                "{actor} {verb} pull request #{} in {repo}: {}\n{}",
                text(pr, &["number"]),
                first_line(&text(pr, &["title"]), 200),
                text(pr, &["html_url"])
            ))
        }
        "issues" => {
            let issue = &body["issue"];
            if !matches!(action.as_str(), "opened" | "closed" | "reopened") {
                return None;
            }
            Some(format!(
                "{actor} {action} issue #{} in {repo}: {}\n{}",
                text(issue, &["number"]),
                first_line(&text(issue, &["title"]), 200),
                text(issue, &["html_url"])
            ))
        }
        "issue_comment" => {
            if action != "created" {
                return None;
            }
            Some(format!(
                "{actor} commented on #{} in {repo}: {}\n{}\n{}",
                text(body, &["issue", "number"]),
                first_line(&text(body, &["issue", "title"]), 200),
                shorten(text(body, &["comment", "body"]).trim(), 300),
                text(body, &["comment", "html_url"])
            ))
        }
        "release" => {
            if action != "published" {
                return None;
            }
            Some(format!(
                "{actor} published {} in {repo}\n{}",
                Some(text(body, &["release", "name"]))
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| text(body, &["release", "tag_name"])),
                text(body, &["release", "html_url"])
            ))
        }
        "workflow_run" => {
            if action != "completed" {
                return None;
            }
            let run = &body["workflow_run"];
            Some(format!(
                "Workflow {} {} on {} in {repo}\n{}",
                text(run, &["name"]),
                match text(run, &["conclusion"]).as_str() {
                    "success" => "passed".to_owned(),
                    "failure" => "failed".to_owned(),
                    other => other.replace('_', " "),
                },
                text(run, &["head_branch"]),
                text(run, &["html_url"])
            ))
        }
        "star" if action == "created" => Some(format!("{actor} starred {repo}")),
        _ => None,
    }
}

/// Plain bodies: `content` (Relay and Discord style) or `text` (Slack style), with
/// Slack attachments and Discord-style embeds folded into lines of text.
pub(super) fn plain_message(body: &serde_json::Value) -> Option<String> {
    let mut parts: Vec<String> = vec![];
    for key in ["content", "text"] {
        let value = text(body, &[key]);
        if !value.trim().is_empty() {
            parts.push(value.trim().to_owned());
            break;
        }
    }
    for list in ["attachments", "embeds"] {
        for item in body[list].as_array().into_iter().flatten().take(10) {
            let mut lines = vec![];
            for key in ["pretext", "author_name", "title"] {
                let value = text(item, &[key]);
                if !value.trim().is_empty() {
                    lines.push(value.trim().to_owned());
                }
            }
            let detail = Some(text(item, &["text"]))
                .filter(|v| !v.trim().is_empty())
                .or_else(|| Some(text(item, &["description"])).filter(|v| !v.trim().is_empty()))
                .or_else(|| Some(text(item, &["fallback"])).filter(|v| !v.trim().is_empty()));
            if let Some(detail) = detail {
                lines.push(detail.trim().to_owned());
            }
            for field in item["fields"].as_array().into_iter().flatten().take(10) {
                let (title, value) = (text(field, &["title"]), text(field, &["value"]));
                let title = if title.is_empty() { text(field, &["name"]) } else { title };
                if !title.is_empty() || !value.is_empty() {
                    lines.push(format!("{title}: {value}"));
                }
            }
            let link = Some(text(item, &["title_link"])).filter(|v| !v.is_empty()).or_else(|| Some(text(item, &["url"])).filter(|v| !v.is_empty()));
            if let Some(link) = link {
                lines.push(link);
            }
            if !lines.is_empty() {
                parts.push(lines.join("\n"));
            }
        }
    }
    let joined = parts.join("\n\n");
    (!joined.trim().is_empty()).then_some(joined)
}

fn json_body(headers: &HeaderMap, body: &[u8]) -> ApiResult<serde_json::Value> {
    let form = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("application/x-www-form-urlencoded"));
    if form {
        // GitHub and Slack can send JSON inside a `payload` form field.
        let payload = url::form_urlencoded::parse(body)
            .find(|(k, _)| k == "payload")
            .map(|(_, v)| v.into_owned())
            .ok_or_else(|| bad("Send JSON, or a form with a payload field"))?;
        serde_json::from_str(&payload).map_err(|_| bad("The payload is not valid JSON"))
    } else {
        serde_json::from_slice(body).map_err(|_| bad("The body is not valid JSON"))
    }
}

#[derive(Deserialize, Default)]
pub(super) struct ExecuteQuery {
    #[serde(default)]
    wait: Option<bool>,
}

async fn execute_as(
    state: AppState,
    hook: String,
    token: String,
    format: &str,
    headers: HeaderMap,
    wait: bool,
    body: Bytes,
) -> ApiResult<Response> {
    if state.0.config.people || hook.len() > 64 || token.len() > 128 {
        return Err(missing());
    }
    if !allow(&hook) {
        return Err(ApiError::cooldown("webhook_rate", "This webhook is posting too often", 10_000, None));
    }
    // Only a caller holding this webhook's secret gets its body read.
    {
        let db = lock(&state.0.db);
        let expected: Option<String> = db
            .query_row("SELECT token_hash FROM webhooks WHERE id=?1", [&hook], |r| r.get(0))
            .optional()?;
        let expected = expected.unwrap_or_default();
        let given = token_hash(&token);
        if expected.is_empty() || !bool::from(subtle::ConstantTimeEq::ct_eq(given.as_bytes(), expected.as_bytes())) {
            return Err(missing());
        }
    }
    // Parsed into a plain JSON value (depth-limited by serde_json) and only
    // read field by field below; no typed deserialization of caller data.
    let content = match format {
        "github" => {
            let event = headers
                .get("x-github-event")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_owned();
            let value = json_body(&headers, &body)?;
            github_message(&event, &value)
        }
        _ => plain_message(&json_body(&headers, &body)?),
    };
    let message = {
        let mut db = lock(&state.0.db);
        let tx = db.transaction()?;
        let found: Option<(String, String, String)> = tx
            .query_row(
                "SELECT channel_id,user_id,token_hash FROM webhooks WHERE id=?1",
                [&hook],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let expected = found.as_ref().map(|f| f.2.as_str()).unwrap_or("");
        let given = token_hash(&token);
        let (channel, user_id) = match found.as_ref() {
            Some((channel, user, _))
                if subtle::ConstantTimeEq::ct_eq(given.as_bytes(), expected.as_bytes()).into() =>
            {
                (channel.clone(), user.clone())
            }
            _ => return Err(missing()),
        };
        require_open(&state, &tx)?;
        if get_channel(&tx, &channel)?.kind != "text" {
            return Err(missing());
        }
        let Some(content) = content else {
            // An event this webhook does not post about, such as GitHub's ping.
            return Ok(StatusCode::NO_CONTENT.into_response());
        };
        let content = shorten(content.trim(), MAX_CONTENT_CHARS);
        if content.starts_with("relay-e2ee:") || !e2ee::valid_message_content(&content) {
            return Err(bad("The message cannot be posted"));
        }
        let message_id = id();
        let created = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        tx.execute(
            "INSERT INTO messages(id,channel_id,recipient_id,author_id,content,created_at,created) VALUES(?1,?2,NULL,?3,?4,?5,?6)",
            params![message_id, channel, user_id, content, created, now()],
        )?;
        tx.execute("INSERT INTO message_order(message_id) VALUES(?1)", [&message_id])?;
        tx.execute("UPDATE webhooks SET last_used_at=?1 WHERE id=?2", params![created, hook])?;
        let message = get_message(&tx, &message_id)?;
        record_change(&tx, &message, "created")?;
        tx.commit()?;
        message
    };
    message_notice(&state, "messages", &message);
    Ok(if wait {
        Json(message).into_response()
    } else {
        StatusCode::NO_CONTENT.into_response()
    })
}

pub(super) async fn execute(
    State(state): State<AppState>,
    Path((hook, token)): Path<(String, String)>,
    Query(query): Query<ExecuteQuery>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<Response> {
    execute_as(state, hook, token, "plain", headers, query.wait.unwrap_or(false), body).await
}

pub(super) async fn execute_format(
    State(state): State<AppState>,
    Path((hook, token, format)): Path<(String, String, String)>,
    Query(query): Query<ExecuteQuery>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<Response> {
    let format = match format.as_str() {
        "github" => "github",
        "slack" => "plain",
        _ => return Err(missing()),
    };
    execute_as(state, hook, token, format, headers, query.wait.unwrap_or(false), body).await
}
