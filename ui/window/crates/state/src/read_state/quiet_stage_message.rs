// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/read_state/utils/QuietStageMessage.ts

use base::constants::channel_constants::message_types;

pub fn is_quiet_stage_message(kind: u32, mention_everyone: bool) -> bool {
    use message_types::{STAGE_END, STAGE_RAISE_HAND, STAGE_SPEAKER, STAGE_START, STAGE_TOPIC};
    matches!(kind, STAGE_START | STAGE_END | STAGE_SPEAKER | STAGE_RAISE_HAND | STAGE_TOPIC) && !mention_everyone
}
