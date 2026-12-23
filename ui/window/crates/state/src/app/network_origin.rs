// SPDX-License-Identifier: AGPL-3.0-or-later
// From packages/instance_bootstrap/src/{NetworkOrigin,EndpointNormalization,OfficialInstance,OfficialWebAppHosts}.ts

use base::Str;

/// An absolute address in its parts, as `URL` reads it. Names with other letters than ASCII are not translated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    /// With its colon: `https:`
    pub protocol: String,
    pub hostname: String,
    /// Empty when it is the usual one.
    pub port: String,
    pub pathname: String,
    /// With its `?`, or empty.
    pub search: String,
    /// With its `#`, or empty.
    pub hash: String,
    pub has_credentials: bool,
}

impl Address {
    pub fn parse(text: &str) -> Option<Self> {
        let (scheme, rest) = text.trim().split_once("://")?;
        let first = scheme.bytes().next()?;
        if !first.is_ascii_alphabetic() || !scheme.bytes().all(|b| b.is_ascii_alphanumeric() || b"+.-".contains(&b)) {
            return None;
        }
        let protocol = format!("{}:", scheme.to_ascii_lowercase());
        let (rest, hash) = split_before(rest, '#');
        let (rest, search) = split_before(rest, '?');
        let (authority, path) = split_before(rest, '/');
        let (has_credentials, host) = match authority.rsplit_once('@') {
            Some((credentials, host)) => (!credentials.trim_matches(':').is_empty(), host),
            None => (false, authority),
        };
        let after_name = if host.starts_with('[') { host.find(']')? + 1 } else { host.find(':').unwrap_or(host.len()) };
        let (hostname, port) = host.split_at(after_name);
        let port = match port.strip_prefix(':') {
            Some("") => String::new(),
            Some(port) if port.bytes().all(|b| b.is_ascii_digit()) => port.parse::<u16>().ok()?.to_string(),
            Some(_) => return None,
            None if port.is_empty() => String::new(),
            None => return None,
        };
        if hostname.is_empty() || hostname.contains(|c: char| c.is_whitespace() || "<>^|\\%".contains(c)) {
            return None;
        }
        let usual = matches!((protocol.as_str(), port.as_str()), ("http:" | "ws:", "80") | ("https:" | "wss:", "443"));
        Some(Self {
            protocol,
            hostname: hostname.to_lowercase(),
            port: if usual { String::new() } else { port },
            pathname: if path.is_empty() { "/".into() } else { path.into() },
            search: if search.len() > 1 { search.into() } else { String::new() },
            hash: if hash.len() > 1 { hash.into() } else { String::new() },
            has_credentials,
        })
    }

    /// The name with the port.
    pub fn host(&self) -> String {
        if self.port.is_empty() {
            self.hostname.clone()
        } else {
            format!("{}:{}", self.hostname, self.port)
        }
    }

    pub fn origin(&self) -> String {
        format!("{}//{}", self.protocol, self.host())
    }

    fn is_http(&self) -> bool {
        matches!(self.protocol.as_str(), "http:" | "https:")
    }
}

impl std::fmt::Display for Address {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}{}{}{}", self.origin(), self.pathname, self.search, self.hash)
    }
}

fn split_before(text: &str, at: char) -> (&str, &str) {
    text.split_at(text.find(at).unwrap_or(text.len()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstanceEndpointKind {
    Api,
    Webapp,
    Gateway,
    Service,
}

pub fn normalize_instance_endpoint(value: &str, kind: InstanceEndpointKind) -> Option<Str> {
    let trimmed = value.trim();
    if value.len() > 8192 || trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with('/') {
        let path = trimmed.trim_end_matches('/');
        let usable = kind == InstanceEndpointKind::Api && !trimmed.starts_with("//") && !trimmed.contains(['?', '#']) && !path.is_empty();
        return usable.then(|| path.to_string().into());
    }
    let candidate = match trimmed.split_once("://") {
        Some((scheme, _)) if scheme.bytes().all(|b| b.is_ascii_alphanumeric() || b"+.-".contains(&b)) => trimmed.to_string(),
        _ => {
            let (authority, rest) = trimmed.split_at(trimmed.find(['/', '?', '#']).unwrap_or(trimmed.len()));
            if authority.matches(':').count() > 1 && !authority.starts_with('[') {
                format!("https://[{authority}]{rest}")
            } else {
                format!("https://{trimmed}")
            }
        }
    };
    let url = Address::parse(&candidate)?;
    let protocol_fits = match kind {
        InstanceEndpointKind::Gateway => matches!(url.protocol.as_str(), "ws:" | "wss:"),
        _ => url.is_http(),
    };
    if !protocol_fits || url.has_credentials || url.port == "0" || !url.search.is_empty() || !url.hash.is_empty() {
        return None;
    }
    let path = url.pathname.trim_end_matches('/');
    if !path.is_empty() && kind == InstanceEndpointKind::Webapp {
        return None;
    }
    Some(format!("{}{path}", url.origin()).into())
}

/// The trimmed text, if it is an absolute address of http or https.
pub fn absolute_http_url(value: &str) -> Option<Str> {
    let trimmed = value.trim();
    Address::parse(trimmed).filter(Address::is_http).map(|_| trimmed.to_string().into())
}

pub const OFFICIAL_INSTANCE_DISPLAY_HOST: &str = "fluxer.com";
pub const OFFICIAL_HOSTED_MEDIA_BASE_URL: &str = "https://fluxer.app/static/img";
pub const OFFICIAL_WEB_APP_HOSTS: &[&str] = &["web.fluxer.app", "web.canary.fluxer.app", "fluxer.com", "canary.fluxer.com"];
pub const OFFICIAL_TRUSTED_DOMAINS: &[&str] = &[
    "fluxer.app",
    "*.fluxer.app",
    "fluxer.com",
    "*.fluxer.com",
    "fluxer.dev",
    "*.fluxer.dev",
    "fluxerstatus.com",
    "*.fluxerstatus.com",
    "fluxer.gg",
    "fluxer.gift",
];
pub const OFFICIAL_INSTANCE_HOSTS: &[&str] = &[
    OFFICIAL_INSTANCE_DISPLAY_HOST,
    "fluxer.app",
    "web.fluxer.app",
    "api.fluxer.app",
    "canary.fluxer.app",
    "web.canary.fluxer.app",
    "api.canary.fluxer.app",
    "canary.fluxer.com",
];

pub fn is_official_instance_host(value: &str) -> bool {
    normalize_instance_endpoint(value, InstanceEndpointKind::Service)
        .and_then(|endpoint| Address::parse(&endpoint))
        .is_some_and(|url| OFFICIAL_INSTANCE_HOSTS.contains(&url.host().as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoints_become_canonical() {
        let service = |text| normalize_instance_endpoint(text, InstanceEndpointKind::Service);
        assert_eq!(service("HTTPS://Relay.Example:443/api//").as_deref(), Some("https://relay.example/api"));
        assert_eq!(service("relay.example:8080").as_deref(), Some("https://relay.example:8080"));
        assert_eq!(service("::1").as_deref(), Some("https://[::1]"));
        assert_eq!(service("https://me:pw@relay.example"), None);
        assert_eq!(service("https://relay.example/?a=1"), None);
        assert_eq!(service("wss://relay.example"), None);
        assert_eq!(service("/api"), None);
        assert_eq!(normalize_instance_endpoint("/api/", InstanceEndpointKind::Api).as_deref(), Some("/api"));
        assert_eq!(normalize_instance_endpoint("https://a.b/c", InstanceEndpointKind::Webapp), None);
        let gateway = normalize_instance_endpoint("ws://relay-app.localhost/gateway", InstanceEndpointKind::Gateway);
        assert_eq!(gateway.as_deref(), Some("ws://relay-app.localhost/gateway"));
        assert!(is_official_instance_host("https://web.fluxer.app/api"));
        assert!(!is_official_instance_host("relay.example"));
    }
}
