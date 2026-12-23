// SPDX-License-Identifier: AGPL-3.0-or-later

use base::{Id, Str};
use serde::{Deserialize, Serialize};
use std::fmt;

/// Whose text and files a composer holds: a channel, or something that is no channel yet
/// (`forum-post:<id>`, `thread-create:<id>`). The source calls it `channelId`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ComposerKey(pub Str);

impl ComposerKey {
    pub fn channel(&self) -> Option<Id> {
        Id::parse(&self.0)
    }
}
impl From<Id> for ComposerKey {
    fn from(channel: Id) -> Self {
        Self(channel.to_string().into())
    }
}
impl From<Str> for ComposerKey {
    fn from(key: Str) -> Self {
        Self(key)
    }
}
impl From<&ComposerKey> for ComposerKey {
    fn from(key: &ComposerKey) -> Self {
        key.clone()
    }
}
impl fmt::Display for ComposerKey {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        to.write_str(&self.0)
    }
}
