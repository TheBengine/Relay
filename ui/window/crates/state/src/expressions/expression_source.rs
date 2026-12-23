// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/state/ExpressionSource.ts

use crate::expressions::expression_metadata_commands::ExpressionKind;
use crate::expressions::expression_source_commands::{fetch_expression_source, ExpressionSourceGuild};
use base::Id;
use rx::ObsMap;
use std::rc::Rc;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum ExpressionSourceState {
    #[default]
    Idle,
    Loading,
    Available(Rc<ExpressionSourceGuild>),
    Unavailable,
}

/// The community that an emoji or a sticker comes from.
#[derive(Default)]
pub struct ExpressionSourceStore {
    sources: ObsMap<(ExpressionKind, Id), ExpressionSourceState>,
}

rx::store!(pub fn expression_source() -> ExpressionSourceStore = ExpressionSourceStore::default(););

impl ExpressionSourceStore {
    pub fn get_source(&self, kind: ExpressionKind, id: Id) -> ExpressionSourceState {
        self.sources.get(&(kind, id)).unwrap_or_default()
    }

    pub async fn fetch_source(&self, kind: ExpressionKind, id: Id) {
        if rx::untracked(|| self.get_source(kind, id)) != ExpressionSourceState::Idle {
            return;
        }
        self.sources.insert((kind, id), ExpressionSourceState::Loading);
        let source = match fetch_expression_source(kind, id).await {
            Ok(Some(guild)) => ExpressionSourceState::Available(Rc::new(guild)),
            _ => ExpressionSourceState::Unavailable,
        };
        self.sources.insert((kind, id), source);
    }

    pub fn reset(&self) {
        self.sources.clear();
    }
}
