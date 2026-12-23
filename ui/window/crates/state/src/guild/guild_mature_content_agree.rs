// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/GuildMatureContentAgree.ts

use crate::messaging::content_warning_utils::{
    get_effective_channel_content_warning, resolve_effective_channel_mature_content, EffectiveSource,
};
use base::constants::guild_constants::content_warning_level;
use base::{Id, Str};
use host::synced::preferences::GuildNsfwAgreements;
use host::synced::{field, synced_field};
use rx::Obs;
use std::cell::Cell;

const LOCAL_STORAGE_KEY: &str = "GuildMatureContentAgreeLocal";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatureContentGateReason {
    None,
    MatureContentCheckRequired,
    ConsentRequired,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgreementScope {
    Channel,
    Category,
    Guild,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedGateContext {
    pub channel_id: Option<Id>,
    pub category_id: Option<Id>,
    pub guild_id: Option<Id>,
    pub effective_mature_content: bool,
    pub mature_content_source: EffectiveSource,
    pub effective_warning_level: u32,
    pub effective_warning_text: Option<Str>,
    pub warning_source: EffectiveSource,
    pub scope: AgreementScope,
    pub scope_id: Option<Id>,
}

/// Which channels, categories and communities the person agreed to see although they may hold content not for everyone.
#[derive(Default)]
pub struct GuildMatureContentAgreeStore {
    agreed_channel_ids: Obs<Vec<Id>>,
    agreed_category_ids: Obs<Vec<Id>>,
    agreed_guild_ids: Obs<Vec<Id>>,
    /// Forums, kept on this computer only.
    local_agreed_channel_ids: Obs<Vec<Id>>,
    local_persisted: Cell<bool>,
}

fn add(ids: &Obs<Vec<Id>>, id: Id) {
    if !rx::untracked(|| ids.with(|ids| ids.contains(&id))) {
        ids.update(|ids| ids.push(id));
    }
}
fn remove(ids: &Obs<Vec<Id>>, id: Id) {
    if rx::untracked(|| ids.with(|ids| ids.contains(&id))) {
        ids.update(|ids| ids.retain(|known| *known != id));
    }
}

impl GuildMatureContentAgreeStore {
    pub fn agree_to_channel(&'static self, channel_id: Id) {
        let channel = rx::untracked(|| crate::channels().get_channel(channel_id));
        if let Some(channel) = channel {
            if let Some(parent) = channel.parent_id.filter(|_| channel.is_thread()) {
                return self.agree_to_channel(parent);
            }
            if channel.is_thread_only() {
                self.persist_local();
                return add(&self.local_agreed_channel_ids, channel_id);
            }
        }
        add(&self.agreed_channel_ids, channel_id);
    }

    fn persist_local(&'static self) {
        if !self.local_persisted.replace(true) {
            host::storage::persist(LOCAL_STORAGE_KEY).field("localAgreedChannelIds", &self.local_agreed_channel_ids).start();
        }
    }

    pub fn agree_to_category(&self, category_id: Id) {
        add(&self.agreed_category_ids, category_id);
    }

    pub fn agree_to_guild(&self, guild_id: Id) {
        add(&self.agreed_guild_ids, guild_id);
    }

    pub fn revoke_channel(&self, channel_id: Id) {
        rx::batch(|| {
            remove(&self.local_agreed_channel_ids, channel_id);
            remove(&self.agreed_channel_ids, channel_id);
        });
    }

    pub fn revoke_category(&self, category_id: Id) {
        remove(&self.agreed_category_ids, category_id);
    }

    pub fn revoke_guild(&self, guild_id: Id) {
        remove(&self.agreed_guild_ids, guild_id);
    }

    pub fn has_agreed_to_channel(&self, channel_id: Id) -> bool {
        self.agreed_channel_ids.with(|ids| ids.contains(&channel_id))
            || self.local_agreed_channel_ids.with(|ids| ids.contains(&channel_id))
    }

    pub fn has_agreed_to_category(&self, category_id: Id) -> bool {
        self.agreed_category_ids.with(|ids| ids.contains(&category_id))
    }

    pub fn has_agreed_to_guild(&self, guild_id: Id) -> bool {
        self.agreed_guild_ids.with(|ids| ids.contains(&guild_id))
    }

    pub fn get_resolved_context(&self, channel_id: Option<Id>, guild_id: Option<Id>) -> ResolvedGateContext {
        let requested = channel_id.and_then(|id| crate::channels().get_channel(id));
        let thread_parent = requested.as_ref().filter(|channel| channel.is_thread()).and_then(|thread| thread.parent_id);
        let channel_id = thread_parent.or(channel_id);
        let channel = match thread_parent {
            Some(parent) => crate::channels().get_channel(parent),
            None => requested,
        };
        let guild_id = channel.as_ref().and_then(|channel| channel.guild_id).or(guild_id);
        let guild = guild_id.and_then(|id| crate::guilds().get_guild(id));
        let category_id = channel.as_ref().and_then(|channel| {
            if channel.is_guild_category() {
                return Some(channel.id);
            }
            crate::channels().get_channel(channel.parent_id?).filter(|parent| parent.is_guild_category()).map(|parent| parent.id)
        });
        let mut found = ResolvedGateContext {
            channel_id,
            category_id,
            guild_id,
            effective_mature_content: false,
            mature_content_source: EffectiveSource::None,
            effective_warning_level: content_warning_level::INHERIT,
            effective_warning_text: None,
            warning_source: EffectiveSource::None,
            scope: AgreementScope::Channel,
            scope_id: channel_id,
        };
        if let Some(channel) = &channel {
            let mature = resolve_effective_channel_mature_content(channel, guild.as_deref());
            let warning = get_effective_channel_content_warning(channel, guild.as_deref());
            (found.effective_mature_content, found.mature_content_source) = (mature.value, mature.source);
            found.effective_warning_level = warning.level;
            found.effective_warning_text = warning.text;
            found.warning_source = warning.source;
        } else if let Some(guild) = &guild {
            (found.effective_mature_content, found.mature_content_source) = (guild.nsfw, EffectiveSource::Guild);
            found.effective_warning_level = guild.content_warning_level;
            found.effective_warning_text = guild.content_warning_text.clone();
            if guild.content_warning_level != content_warning_level::INHERIT {
                found.warning_source = EffectiveSource::Guild;
            }
        }
        let is_category = channel.is_some_and(|channel| channel.is_guild_category());
        found.choose_scope(is_category);
        found
    }

    pub fn is_gated_content(&self, channel_id: Option<Id>, guild_id: Option<Id>) -> bool {
        let found = self.get_resolved_context(channel_id, guild_id);
        found.effective_mature_content || found.has_warning()
    }

    fn has_effective_agreement(&self, found: &ResolvedGateContext) -> bool {
        match found.scope {
            AgreementScope::Guild => found.scope_id.or(found.guild_id).is_some_and(|id| self.has_agreed_to_guild(id)),
            AgreementScope::Category => found.scope_id.or(found.category_id).is_some_and(|id| self.has_agreed_to_category(id)),
            AgreementScope::Channel => found.scope_id.or(found.channel_id).is_some_and(|id| self.has_agreed_to_channel(id)),
        }
    }

    pub fn get_gate_reason(&self, channel_id: Option<Id>, guild_id: Option<Id>) -> MatureContentGateReason {
        let found = self.get_resolved_context(channel_id, guild_id);
        if self.is_guild_closed_to_viewer(found.guild_id) {
            return MatureContentGateReason::MatureContentCheckRequired;
        }
        if !found.effective_mature_content && !found.has_warning() {
            return MatureContentGateReason::None;
        }
        if found.effective_mature_content && viewer_may_not() {
            return MatureContentGateReason::MatureContentCheckRequired;
        }
        if self.has_effective_agreement(&found) {
            return MatureContentGateReason::None;
        }
        MatureContentGateReason::ConsentRequired
    }

    pub fn should_show_gate(&self, channel_id: Option<Id>, guild_id: Option<Id>) -> bool {
        self.get_gate_reason(channel_id, guild_id) != MatureContentGateReason::None
    }

    pub fn is_guild_closed_to_viewer(&self, guild_id: Option<Id>) -> bool {
        guild_id.and_then(|id| crate::guilds().get_guild(id)).is_some_and(|guild| guild.nsfw) && viewer_may_not()
    }
}

/// `matureContentAllowed` of the present user, when there is one.
fn viewer_may_not() -> bool {
    crate::users().get_current_user().is_some_and(|me| !me.nsfw_allowed.or(false))
}

impl ResolvedGateContext {
    fn has_warning(&self) -> bool {
        self.effective_warning_level == content_warning_level::CONTENT_WARNING
    }

    /// Agreeing counts for the place that the most particular of the reasons comes from.
    fn choose_scope(&mut self, channel_is_category: bool) {
        let mut source = if self.effective_mature_content { self.mature_content_source } else { EffectiveSource::None };
        if self.has_warning() {
            source = source.max(self.warning_source);
        }
        (self.scope, self.scope_id) = match source {
            EffectiveSource::Guild => (AgreementScope::Guild, self.guild_id),
            EffectiveSource::Parent => (AgreementScope::Category, self.category_id),
            EffectiveSource::Channel if channel_is_category => (AgreementScope::Category, self.channel_id),
            _ => (AgreementScope::Channel, self.channel_id),
        };
    }
}

fn to_message(store: &GuildMatureContentAgreeStore) -> GuildNsfwAgreements {
    let texts = |ids: &Obs<Vec<Id>>| ids.with(|ids| ids.iter().map(|id| Str::from(id.to_string())).collect());
    GuildNsfwAgreements {
        agreed_channel_ids: texts(&store.agreed_channel_ids),
        agreed_category_ids: texts(&store.agreed_category_ids),
        agreed_guild_ids: texts(&store.agreed_guild_ids),
        ..Default::default()
    }
}

fn apply_message(store: &GuildMatureContentAgreeStore, message: &GuildNsfwAgreements) {
    let ids = |texts: &[Str]| texts.iter().filter_map(|text| Id::parse(text)).collect();
    store.agreed_channel_ids.set(ids(&message.agreed_channel_ids));
    store.agreed_category_ids.set(ids(&message.agreed_category_ids));
    store.agreed_guild_ids.set(ids(&message.agreed_guild_ids));
}

pub fn start() {
    let store = guild_mature_content_agree();
    if host::storage::app().get(LOCAL_STORAGE_KEY).is_some() {
        store.persist_local();
    }
    synced_field(field::GUILD_NSFW_AGREEMENTS, store, to_message, apply_message).start();
}

rx::store!(pub fn guild_mature_content_agree() -> GuildMatureContentAgreeStore = GuildMatureContentAgreeStore::default(););

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_most_particular_reason_decides() {
        let scope = |mature: Option<EffectiveSource>, warning: Option<EffectiveSource>, is_category| {
            let mut found = ResolvedGateContext {
                channel_id: Some(Id(1)),
                category_id: Some(Id(2)),
                guild_id: Some(Id(3)),
                effective_mature_content: mature.is_some(),
                mature_content_source: mature.unwrap_or_default(),
                effective_warning_level: warning.is_some().into(),
                effective_warning_text: None,
                warning_source: warning.unwrap_or_default(),
                scope: AgreementScope::Channel,
                scope_id: None,
            };
            found.choose_scope(is_category);
            (found.scope, found.scope_id.map(|id| id.0))
        };
        use EffectiveSource::{Channel, Guild, Parent};
        assert_eq!(scope(Some(Guild), None, false), (AgreementScope::Guild, Some(3)));
        assert_eq!(scope(Some(Guild), Some(Parent), false), (AgreementScope::Category, Some(2)));
        assert_eq!(scope(Some(Channel), Some(Guild), false), (AgreementScope::Channel, Some(1)));
        assert_eq!(scope(Some(Channel), None, true), (AgreementScope::Category, Some(1)));
        assert_eq!(scope(None, None, false), (AgreementScope::Channel, Some(1)));
    }
}
