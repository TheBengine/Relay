// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/my_profile_tab/ProfileAssetCustomizationStateMachine.ts

//! My picture or banner while it is being changed. Only the one for everywhere: Relay has one profile per person.

use base::Id;
use ui::components::form::RemoteFormResetReason;
use view::Str;

/// What the server has: whose it is, and whether there is one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Remote {
    pub user: Option<Id>,
    pub has_asset: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AssetState {
    remote: Remote,
    /// The new one, as a `data:` address.
    pub preview_url: Option<Str>,
    pub has_cleared: bool,
    /// Saved a moment ago: what the server had before is not shown again.
    just_saved: bool,
}

impl AssetState {
    pub fn is_dirty(&self) -> bool {
        self.preview_url.is_some() || self.has_cleared
    }

    pub fn has_asset(&self) -> bool {
        !self.has_cleared && (self.remote.has_asset || self.preview_url.is_some())
    }

    pub fn uploaded(&self, url: Str) -> Self {
        Self { preview_url: Some(url), has_cleared: false, just_saved: false, ..self.clone() }
    }

    pub fn cleared(&self) -> Self {
        Self { preview_url: None, has_cleared: true, just_saved: false, ..self.clone() }
    }

    pub fn applied(&self, remote: Remote, reason: RemoteFormResetReason) -> Self {
        let is_committed = reason == RemoteFormResetReason::Commit;
        let is_forced = is_committed || reason == RemoteFormResetReason::ExplicitReset || remote.user != self.remote.user;
        if !is_forced && (self.is_dirty() || (self.just_saved && remote != self.remote)) {
            return self.clone();
        }
        Self { remote, just_saved: is_committed, ..Self::default() }
    }

    /// What is sent: nothing, `null` for none, or the new one.
    pub fn patch(&self) -> Option<Option<Str>> {
        self.is_dirty().then(|| self.preview_url.clone().filter(|_| !self.has_cleared))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_server_until_something_is_changed() {
        let remote = |has_asset| Remote { user: Some(Id(1)), has_asset };
        let clean = AssetState::default().applied(remote(true), RemoteFormResetReason::Initial);
        assert!(clean.has_asset() && !clean.is_dirty() && clean.patch().is_none());

        let removed = clean.cleared();
        assert_eq!((removed.has_asset(), removed.patch()), (false, Some(None)));
        assert_eq!(removed.applied(remote(true), RemoteFormResetReason::RemoteClean), removed);
        assert!(removed.applied(remote(true), RemoteFormResetReason::ExplicitReset).has_asset());

        let new = removed.uploaded("data:x".into());
        assert_eq!((new.has_asset(), new.patch()), (true, Some(Some("data:x".into()))));
        let saved = clean.cleared().applied(remote(false), RemoteFormResetReason::Commit);
        assert!(!saved.applied(remote(true), RemoteFormResetReason::RemoteClean).has_asset(), "an old answer is late");
    }
}
