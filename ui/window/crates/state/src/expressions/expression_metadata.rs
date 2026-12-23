// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/state/ExpressionMetadata.ts

use crate::channel::shared_work::SharedWork;
use crate::expressions::expression_metadata_commands::{fetch_metadata, ExpressionKind, ExpressionMetadata};
use base::Id;
use host::http::Error;
use rx::ObsMap;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

type Key = (ExpressionKind, Id);
type Fetched = Result<Rc<ExpressionMetadata>, Error>;

#[derive(Clone, Default, PartialEq)]
pub struct ExpressionMetadataRequestState {
    pub loading: bool,
    pub error: Option<Error>,
    pub data: Option<Rc<ExpressionMetadata>>,
}

/// Whose an emoji or a sticker is that this account does not have itself.
#[derive(Default)]
pub struct ExpressionMetadataStore {
    metadata: ObsMap<Key, ExpressionMetadataRequestState>,
    pending: RefCell<HashMap<Key, SharedWork<Fetched>>>,
}

rx::store!(pub fn expression_metadata() -> ExpressionMetadataStore = ExpressionMetadataStore::default(););

impl ExpressionMetadataStore {
    pub fn get_emoji_metadata(&self, emoji_id: Id) -> ExpressionMetadataRequestState {
        self.metadata.get(&(ExpressionKind::Emoji, emoji_id)).unwrap_or_default()
    }
    pub fn get_sticker_metadata(&self, sticker_id: Id) -> ExpressionMetadataRequestState {
        self.metadata.get(&(ExpressionKind::Sticker, sticker_id)).unwrap_or_default()
    }

    pub async fn fetch_emoji_metadata(&'static self, emoji_id: Id) -> Fetched {
        self.fetch((ExpressionKind::Emoji, emoji_id)).await
    }
    pub async fn fetch_sticker_metadata(&'static self, sticker_id: Id) -> Fetched {
        self.fetch((ExpressionKind::Sticker, sticker_id)).await
    }

    async fn fetch(&'static self, key: Key) -> Fetched {
        let running = self.pending.borrow().get(&key).cloned();
        if let Some(running) = running {
            return running.wait().await;
        }
        if let Some(data) = rx::untracked(|| self.metadata.get(&key)).and_then(|known| known.data) {
            return Ok(data);
        }
        self.metadata.insert_always(key, ExpressionMetadataRequestState { loading: true, ..Default::default() });
        let work = SharedWork::start(async move {
            let fetched = fetch_metadata(key.0, key.1).await.map(Rc::new);
            self.pending.borrow_mut().remove(&key);
            let (data, error) = match fetched.clone() {
                Ok(data) => (Some(data), None),
                Err(error) => (None, Some(error)),
            };
            self.metadata.insert_always(key, ExpressionMetadataRequestState { loading: false, error, data });
            fetched
        });
        self.pending.borrow_mut().insert(key, work.clone());
        work.wait().await
    }

    pub fn reset(&self) {
        self.metadata.clear();
        self.pending.borrow_mut().clear();
    }
}
