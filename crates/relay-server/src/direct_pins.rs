use super::*;

// Direct pins belong to both participants. No community role grants access.
fn direct_pair<'a>(db: &Connection, user: &'a str, peer: &'a str) -> ApiResult<(&'a str, &'a str)> {
    social::direct_access(db, user, peer)?;
    Ok(if user < peer {
        (user, peer)
    } else {
        (peer, user)
    })
}

pub(super) async fn direct_pins(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(peer): Path<String>,
) -> ApiResult<Json<Vec<PinnedMessage>>> {
    let auth = state.auth(&headers)?;
    let db = lock(&state.0.db);
    let (a, b) = direct_pair(&db, &auth.user.id, &peer)?;
    let mut q = db.prepare("SELECT message_id,pinned_by,pinned_at FROM direct_pins WHERE a=?1 AND b=?2 ORDER BY pinned_ms DESC,message_id LIMIT ?3")?;
    let mut rows = q.query(params![a, b, MAX_CHANNEL_PINS])?;
    let mut pins = Vec::new();
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        check_direct_message(&db, &id, &auth.user.id, &peer)?;
        pins.push(PinnedMessage {
            message: get_message(&db, &id)?,
            pinned_by: get_user(&db, &row.get::<_, String>(1)?)?,
            pinned_at: row.get(2)?,
        });
    }
    Ok(Json(pins))
}

fn check_direct_message(db: &Connection, id: &str, user: &str, peer: &str) -> ApiResult<()> {
    let (channel, to, from) = message_access(db, id, user)?;
    if channel.is_some()
        || !((from == user && to.as_deref() == Some(peer))
            || (from == peer && to.as_deref() == Some(user)))
    {
        return Err(forbidden());
    }
    Ok(())
}

pub(super) async fn direct_pin(
    State(state): State<AppState>,
    headers: HeaderMap,
    method: axum::http::Method,
    Path((peer, id)): Path<(String, String)>,
) -> ApiResult<StatusCode> {
    let auth = state.auth(&headers)?;
    let message = {
        let mut db = lock(&state.0.db);
        let tx = db.transaction()?;
        let (a, b) = direct_pair(&tx, &auth.user.id, &peer)?;
        check_direct_message(&tx, &id, &auth.user.id, &peer)?;
        let changed = if method == axum::http::Method::DELETE {
            tx.execute(
                "DELETE FROM direct_pins WHERE message_id=?1 AND a=?2 AND b=?3",
                params![id, a, b],
            )?
        } else {
            let (count,exists):(usize,bool) = tx.query_row(
                "SELECT COUNT(*),COUNT(CASE WHEN message_id=?3 THEN 1 END) FROM direct_pins WHERE a=?1 AND b=?2",
                params![a,b,id], |r| Ok((r.get(0)?,r.get(1)?)))?;
            if exists {
                return Ok(StatusCode::NO_CONTENT);
            }
            if count >= MAX_CHANNEL_PINS {
                return Err(ApiError::new(
                    StatusCode::CONFLICT,
                    "This conversation already has 50 pinned messages",
                ));
            }
            let at = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
            tx.execute("INSERT INTO direct_pins(message_id,a,b,pinned_by,pinned_at,pinned_ms) VALUES(?1,?2,?3,?4,?5,?6)",
                params![id,a,b,auth.user.id,at,now_ms()])?
        };
        if changed == 0 {
            return Ok(StatusCode::NO_CONTENT);
        }
        let message = get_message(&tx, &id)?;
        record_change(&tx, &message, "updated")?;
        tx.commit()?;
        message
    };
    message_notice(&state, "messages", &message);
    message_notice(&state, "pins", &message);
    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Deserialize)]
pub(super) struct ThreadPage {
    before: Option<String>,
}

/// A thread is rooted at an ordinary private message. Replies keep the DM's
/// encryption group, block rules, delivery receipts and deletion semantics.
pub(super) async fn thread(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((peer, root)): Path<(String, String)>,
    axum::extract::Query(page): axum::extract::Query<ThreadPage>,
) -> ApiResult<Json<HistoryPage>> {
    let auth = state.auth(&headers)?;
    let db = lock(&state.0.db);
    let (a, b) = direct_pair(&db, &auth.user.id, &peer)?;
    check_direct_message(&db, &root, &auth.user.id, &peer)?;
    let before = if let Some(cursor) = page.before {
        check_direct_message(&db, &cursor, &auth.user.id, &peer)?;
        db.query_row("SELECT o.sequence FROM message_order o JOIN messages m ON m.id=o.message_id WHERE m.id=?1 AND m.reply_to_id=?2", params![cursor,root], |r|r.get::<_,i64>(0)).optional()?.ok_or_else(missing)?
    } else {
        i64::MAX
    };
    let mut q = db.prepare(
        "SELECT m.id FROM messages m JOIN message_order o ON o.message_id=m.id
        WHERE m.channel_id IS NULL AND m.reply_to_id=?1 AND o.sequence<?4 AND
        ((m.author_id=?2 AND m.recipient_id=?3) OR (m.author_id=?3 AND m.recipient_id=?2))
        ORDER BY o.sequence DESC LIMIT 51",
    )?;
    let ids = q
        .query_map(params![root, a, b, before], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    let mut messages = vec![get_message(&db, &root)?];
    for id in ids.iter().take(50).rev() {
        messages.push(get_message(&db, id)?);
    }
    let next_before = (ids.len() > 50).then(|| messages[1].sequence);
    let latest_sequence = messages.last().unwrap().sequence;
    Ok(Json(HistoryPage {
        messages,
        next_before,
        latest_sequence,
    }))
}
