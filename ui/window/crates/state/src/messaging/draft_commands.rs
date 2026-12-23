// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/commands/DraftCommands.ts

use crate::messaging::composer_key::ComposerKey;
use crate::messaging::messaging_drafts::MentionSegment;
use crate::messaging_drafts;
use host::log::Logger;
use host::storage::UNAUTHENTICATED_SCOPE;

const LOGGER: Logger = Logger::new("Draft");

/// `owner`: the key of an account (`session().account_key()`), or `None` for nobody signed in.
pub fn owns_active_drafts(owner: Option<&str>) -> bool {
    host::storage::app().scope() == owner.unwrap_or(UNAUTHENTICATED_SCOPE)
}

pub fn create_draft(owner: Option<&str>, channel_id: impl Into<ComposerKey>, content: &str, segments: Option<&[MentionSegment]>) -> bool {
    let channel_id = channel_id.into();
    if !owns_active_drafts(owner) {
        LOGGER.debug(format!("Dropping a draft for channel {channel_id} owned by another account"));
        return false;
    }
    LOGGER.debug(format!("Creating draft for channel {channel_id}"));
    messaging_drafts().create_draft(channel_id, content, segments);
    true
}

pub fn delete_draft(owner: Option<&str>, channel_id: impl Into<ComposerKey>) -> bool {
    let channel_id = channel_id.into();
    if !owns_active_drafts(owner) {
        LOGGER.debug(format!("Keeping the draft for channel {channel_id} owned by another account"));
        return false;
    }
    LOGGER.debug(format!("Deleting draft for channel {channel_id}"));
    messaging_drafts().delete_draft(channel_id);
    true
}
