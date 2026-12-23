// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/trusted_domain/state/TrustedDomain.ts

//! Links to these sites open without a question.

use crate::app::network_origin::{Address, OFFICIAL_TRUSTED_DOMAINS};
use crate::{runtime_config, user_settings};
use base::wire::{self, Field};
use base::Str;

const TRUST_EVERYTHING_PATTERN: &str = "*";

fn to_comparable_host(hostname: &str) -> String {
    let lower = hostname.trim().to_lowercase();
    lower.strip_suffix('.').map(str::to_string).unwrap_or(lower)
}

fn covers_host(pattern: &str, hostname: &str) -> bool {
    let pattern = to_comparable_host(pattern);
    if pattern == TRUST_EVERYTHING_PATTERN {
        return true;
    }
    match pattern.strip_prefix("*.") {
        None => hostname == pattern,
        Some(base) => hostname == base || hostname.strip_suffix(base).is_some_and(|rest| rest.ends_with('.')),
    }
}

fn configured_trusted_domain_patterns() -> Vec<Str> {
    let config = runtime_config();
    let endpoints = [
        config.web_app_endpoint(),
        config.marketing_endpoint(),
        config.api_public_endpoint(),
        config.invite_endpoint(),
        config.gift_endpoint(),
        config.media_endpoint(),
        config.static_cdn_endpoint(),
        config.status_page_url(),
    ];
    let mut patterns: Vec<Str> = endpoints.iter().filter_map(|endpoint| Some(Address::parse(endpoint)?.hostname.into())).collect();
    let named = config.app_public();
    patterns.extend(named.branding.trusted_domains.iter().filter(|domain| *domain != TRUST_EVERYTHING_PATTERN).cloned());
    patterns
}

#[derive(Default)]
pub struct TrustedDomainStore {}

impl TrustedDomainStore {
    pub fn trusted_domains(&self) -> Vec<Str> {
        user_settings().trusted_domains().to_vec()
    }

    pub fn trust_all_domains(&self) -> bool {
        user_settings().trust_all_domains()
    }

    pub async fn add_trusted_domain(&self, domain: &str) -> Result<(), host::http::Error> {
        let mut domains = rx::untracked(|| self.trusted_domains());
        if rx::untracked(|| self.trust_all_domains()) || domains.iter().any(|known| known == domain) {
            return Ok(());
        }
        domains.push(domain.to_string().into());
        save(domains).await
    }

    pub async fn clear_all_trusted_domains(&self) -> Result<(), host::http::Error> {
        save(Vec::new()).await
    }

    pub async fn set_trust_all_domains(&self, trust_all: bool) -> Result<(), host::http::Error> {
        save(if trust_all { vec![Str::Static(TRUST_EVERYTHING_PATTERN)] } else { Vec::new() }).await
    }

    pub fn is_trusted_domain(&self, hostname: &str) -> bool {
        if self.trust_all_domains() {
            return true;
        }
        let hostname = to_comparable_host(hostname);
        let here = to_comparable_host(&page_hostname());
        (!here.is_empty() && hostname == here)
            || OFFICIAL_TRUSTED_DOMAINS.iter().any(|pattern| covers_host(pattern, &hostname))
            || configured_trusted_domain_patterns().iter().any(|pattern| covers_host(pattern, &hostname))
            || self.trusted_domains().iter().any(|pattern| covers_host(pattern, &hostname))
    }

    pub fn get_trusted_domains_count(&self) -> usize {
        if self.trust_all_domains() {
            0
        } else {
            self.trusted_domains().len()
        }
    }
}

async fn save(domains: Vec<Str>) -> Result<(), host::http::Error> {
    user_settings().save_settings(wire::UserSettings { trusted_domains: Field::Is(domains), ..Default::default() }).await
}

fn page_hostname() -> String {
    #[cfg(target_arch = "wasm32")]
    return view::dom::window().location().hostname().unwrap_or_default();
    #[cfg(not(target_arch = "wasm32"))]
    String::new()
}

rx::store!(pub fn trusted_domain() -> TrustedDomainStore = TrustedDomainStore::default(););

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_cover_their_own_names_only() {
        assert!(covers_host("*.Example.com.", "a.b.example.com") && covers_host("*.example.com", "example.com"));
        assert!(!covers_host("*.example.com", "badexample.com") && !covers_host("example.com", "a.example.com"));
        assert!(covers_host("*", "anything"));
    }
}
