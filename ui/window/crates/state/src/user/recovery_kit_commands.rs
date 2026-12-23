// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/commands/RecoveryKitCommands.ts

use crate::app::endpoints;
use crate::slots::{RecoveryKit, Toast, RECOVERY_KIT, TOAST};
use crate::{recovery_kit_status, users};
use base::wire::{Field, RecoveryKitCreateResponse, RecoveryKitStatusResponse, When};
use base::{tr, Id, Str};
use host::http::{self, Error};
use host::log::Logger;
use serde_json::{json, Value};
use std::rc::Rc;

const LOGGER: Logger = Logger::new("RecoveryKit");

fn tell_failure() {
    let text = tr!("Couldn't create your recovery kit. You can create one later in your account settings.");
    TOAST.call(Toast { kind: "error", text });
}

pub fn remember_recovery_kit(user_id: Id, created_at: When) {
    recovery_kit_status().set_status(user_id, &RecoveryKitStatusResponse { has_recovery_kit: true, created_at: Field::Is(created_at) });
}

async fn create_recovery_kit(user_id: Option<Id>, proof: &Value) -> Result<RecoveryKitCreateResponse, Error> {
    match http::post(endpoints::USER_RECOVERY_KIT).json(proof).send::<RecoveryKitCreateResponse>().await {
        Ok(kit) => {
            if let Some(user_id) = user_id {
                remember_recovery_kit(user_id, kit.created_at);
            }
            LOGGER.debug("Created a recovery kit");
            Ok(kit)
        }
        Err(error) => {
            LOGGER.error(format!("Failed to create recovery kit: {}", error.message));
            Err(error)
        }
    }
}

pub async fn fetch_recovery_kit_status() -> Result<RecoveryKitStatusResponse, Error> {
    let user_id = users().current_user_id();
    match http::get(endpoints::USER_RECOVERY_KIT).send::<RecoveryKitStatusResponse>().await {
        Ok(status) => {
            if let Some(user_id) = user_id {
                recovery_kit_status().set_status(user_id, &status);
            }
            Ok(status)
        }
        Err(error) => {
            LOGGER.error(format!("Failed to fetch recovery kit status: {}", error.message));
            Err(error)
        }
    }
}

async fn current_user_has_recovery_kit(user_id: Option<Id>) -> bool {
    match user_id.and_then(|user_id| recovery_kit_status().get(user_id)) {
        Some(known) => known.has_recovery_kit,
        None => fetch_recovery_kit_status().await.map_or(true, |status| status.has_recovery_kit),
    }
}

fn open(kit: RecoveryKitCreateResponse, reason: &'static str, name: (Option<Str>, Option<Str>), on_done: Option<Rc<dyn Fn()>>) {
    RECOVERY_KIT.call(RecoveryKit {
        recovery_key: kit.recovery_key,
        created_at: kit.created_at.ms(),
        username: name.0,
        discriminator: name.1,
        reason,
        on_done,
    });
}

pub async fn create_and_show_recovery_kit(on_done: Option<Rc<dyn Fn()>>) -> Result<(), Error> {
    let user_id = users().current_user_id();
    let replacing = current_user_has_recovery_kit(user_id).await;
    let kit = create_recovery_kit(user_id, &json!({})).await?;
    open(kit, if replacing { "replaced" } else { "created" }, (None, None), on_done);
    Ok(())
}

pub async fn create_recovery_kit_with_password_and_open(
    user_id: Id,
    password: Str,
    username: Option<Str>,
    discriminator: Option<Str>,
    on_done: Option<Rc<dyn Fn()>>,
) -> bool {
    match create_recovery_kit(Some(user_id), &json!({ "password": password })).await {
        Ok(kit) => {
            open(kit, "created", (username, discriminator), on_done);
            true
        }
        Err(_) => {
            tell_failure();
            false
        }
    }
}

pub async fn replace_recovery_kit_after_password_change(new_password: Str) {
    let Some(user_id) = users().current_user_id() else { return };
    recovery_kit_status().set_status(user_id, &RecoveryKitStatusResponse { has_recovery_kit: false, created_at: Field::Null });
    let by_second_factor = users().get_current_user().is_some_and(|user| user.mfa_enabled.or(false));
    let proof = if by_second_factor { json!({}) } else { json!({ "password": new_password }) };
    match create_recovery_kit(Some(user_id), &proof).await {
        Ok(kit) => open(kit, "replaced", (None, None), None),
        Err(_) => tell_failure(),
    }
}
