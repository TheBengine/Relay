// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/emoji/utils/SentExpressionUsage.ts

//! Emojis, stickers and saved media of a message are counted once the server has it.

use crate::messaging::tasks::{spawn, Shared};
use crate::{channels, emoji, emoji_sticker, memes_picker, sticker_picker, users};
use base::{wire, Id, Str};
use indexmap::IndexMap;
use std::cell::RefCell;

const MAX_UNSENT_EXPRESSIONS: usize = 100;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SentExpressions {
    pub content: Str,
    pub sticker_ids: Vec<Id>,
    pub favorite_meme_id: Option<Id>,
}

#[derive(Clone, Debug)]
struct UnsentExpressions {
    channel_id: Id,
    user_id: Option<Id>,
    sent: SentExpressions,
}

thread_local! {
    static UNSENT_BY_NONCE: RefCell<IndexMap<Id, UnsentExpressions>> = RefCell::default();
}

pub fn record_sent_expression_usage(channel_id: Id, sent: &SentExpressions) {
    rx::untracked(|| {
        emoji().record_message_emoji_uses(channels().get_channel(channel_id).as_deref(), &sent.content);
        for sticker in sent.sticker_ids.iter().filter_map(|id| emoji_sticker().get_sticker_by_id(*id)) {
            sticker_picker().record_sticker_use(&sticker);
        }
        if let Some(meme_id) = sent.favorite_meme_id {
            memes_picker().record_meme_use(meme_id);
        }
    });
}

/// `sending` answers `None` when the message was not sent; it may be tried again with the same `nonce`.
fn record_when_sent(sending: Shared<Option<wire::Message>>, unsent: UnsentExpressions, nonce: Option<Id>) {
    spawn(async move {
        if sending.wait().await.is_some() {
            if rx::untracked(|| users().current_user_id()) == unsent.user_id {
                record_sent_expression_usage(unsent.channel_id, &unsent.sent);
            }
        } else if let Some(nonce) = nonce {
            UNSENT_BY_NONCE.with_borrow_mut(|all| {
                all.shift_remove(&nonce);
                all.insert(nonce, unsent);
                all.drain(..all.len().saturating_sub(MAX_UNSENT_EXPRESSIONS));
            });
        }
    });
}

pub fn record_expression_usage_when_sent(
    channel_id: Id,
    sending: Shared<Option<wire::Message>>,
    sent: SentExpressions,
    nonce: Option<Id>,
) {
    let user_id = rx::untracked(|| users().current_user_id());
    record_when_sent(sending, UnsentExpressions { channel_id, user_id, sent }, nonce);
}

pub fn record_retried_expression_usage_when_sent(nonce: Id, sending: Shared<Option<wire::Message>>) {
    let unsent = UNSENT_BY_NONCE.with_borrow_mut(|all| all.shift_remove(&nonce));
    if let Some(unsent) = unsent {
        record_when_sent(sending, unsent, Some(nonce));
    }
}
