// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/relationship/commands/RelationshipCommands.ts

use crate::app::endpoints;
use base::constants::user_constants::relationship_types;
use base::Id;
use host::http::{self, Error};
use host::log::Logger;
use serde_json::json;

const LOGGER: Logger = Logger::new("RelationshipCommands");

fn told(result: Result<(), Error>, what: &str) -> Result<(), Error> {
    result.inspect_err(|error| LOGGER.error(format!("Failed to {what}: {error}")))
}

pub async fn send_friend_request(user_id: Id, staff_force_accept: bool) -> Result<(), Error> {
    let body = if staff_force_accept { json!({"staff_force_accept": true}) } else { json!({}) };
    told(http::post(endpoints::user_relationship(user_id)).json(&body).done().await, "send friend request")
}

pub async fn send_friend_request_by_tag(username: &str, discriminator: &str) -> Result<(), Error> {
    let body = json!({"username": username, "discriminator": discriminator});
    told(http::post(endpoints::USER_RELATIONSHIPS).json(&body).done().await, "send friend request by tag")
}

pub async fn accept_friend_request(user_id: Id) -> Result<(), Error> {
    told(http::put(endpoints::user_relationship(user_id)).done().await, "accept friend request")
}

pub async fn remove_relationship(user_id: Id) -> Result<(), Error> {
    told(http::delete(endpoints::user_relationship(user_id)).done().await, "remove relationship")
}

pub async fn block_user(user_id: Id) -> Result<(), Error> {
    let body = json!({"type": relationship_types::BLOCKED});
    told(http::put(endpoints::user_relationship(user_id)).json(&body).done().await, "block user")
}

pub async fn update_friend_nickname(user_id: Id, nickname: Option<&str>) -> Result<(), Error> {
    let body = json!({"nickname": nickname});
    told(http::patch(endpoints::user_relationship(user_id)).json(&body).done().await, "update friend nickname")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::messaging::tasks::{settle, spawn};
    use host::http::{Body, Reply};
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn what_is_asked() {
        let asked = Rc::new(RefCell::new(Vec::new()));
        let log = asked.clone();
        http::answer_with(move |out| {
            let body = if let Body::Json(body) = &out.body { body.to_string() } else { String::new() };
            log.borrow_mut().push(format!("{:?} {} {body}", out.method, out.path));
            Reply::of(204, json!(null))
        });
        spawn(async {
            send_friend_request(Id(1), false).await.unwrap();
            send_friend_request_by_tag("ann", "0001").await.unwrap();
            block_user(Id(1)).await.unwrap();
            update_friend_nickname(Id(1), None).await.unwrap();
            crate::user::user_note_commands::update(Id(1), Some("hi")).await.unwrap();
        });
        settle();
        let asked = asked.borrow().join("\n").to_lowercase();
        assert_eq!(asked, "\
            post /users/@me/relationships/1 {}\n\
            post /users/@me/relationships {\"discriminator\":\"0001\",\"username\":\"ann\"}\n\
            put /users/@me/relationships/1 {\"type\":2}\n\
            patch /users/@me/relationships/1 {\"nickname\":null}\n\
            put /users/@me/notes/1 {\"note\":\"hi\"}");
    }
}
