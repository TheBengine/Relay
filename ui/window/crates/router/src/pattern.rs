// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the window uses of the browser's `URLPattern`: `/a/:name/:maybe?`, and `*` for "anything".

use std::rc::Rc;
use view::Str;

/// The named pieces of an address. Undecoded, as `URLPattern` gives them.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Params(Rc<[(&'static str, Str)]>);

impl Params {
    pub fn get(&self, name: &str) -> Option<&Str> {
        self.0.iter().find(|(n, _)| *n == name).map(|(_, value)| value)
    }
}

#[derive(Clone)]
pub struct Pattern(Option<&'static str>);

impl Pattern {
    pub const fn new(path: Option<&'static str>) -> Self {
        Self(path)
    }

    pub fn exec(&self, pathname: &str) -> Option<Params> {
        // The source keeps the whole address as group "0", so a layout without a path of its own
        // counts as changed (and its guard runs again) with every address.
        let Some(pattern) = self.0 else { return Some(Params(Rc::new([("0", Str::from(pathname.to_string()))]))) };
        if pattern == "/" {
            return (pathname == "/").then(Params::default);
        }
        let mut given = pathname.strip_prefix('/')?.split('/');
        let mut found = Vec::new();
        for wanted in pattern.strip_prefix('/')?.split('/') {
            if wanted == "*" {
                return given.next().is_some().then(|| Params(found.into()));
            }
            let Some(name) = wanted.strip_prefix(':') else {
                if given.next() != Some(wanted) {
                    return None;
                }
                continue;
            };
            match (name.strip_suffix('?'), given.next()) {
                (_, Some("")) | (None, None) => return None,
                (Some(_), None) => {}
                (optional, Some(value)) => found.push((optional.unwrap_or(name), Str::from(value.to_string()))),
            }
        }
        given.next().is_none().then(|| Params(found.into()))
    }

    /// Longer patterns first, then those with fewer placeholders.
    pub fn rank(&self) -> (std::cmp::Reverse<usize>, usize) {
        let segments = || self.0.unwrap_or("").split('/').filter(|s| !s.is_empty());
        (std::cmp::Reverse(segments().count()), segments().filter(|s| s.starts_with(':') || *s == "*").count())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn star_takes_the_rest() {
        let any = Pattern::new(Some("/channels/*"));
        assert!(any.exec("/channels/@me").is_some() && any.exec("/channels/1/2").is_some());
        assert!(any.exec("/channels").is_none() && any.exec("/login").is_none());
    }

    fn run(pattern: &'static str, path: &str) -> Option<Vec<(&'static str, String)>> {
        Pattern::new(Some(pattern)).exec(path).map(|p| p.0.iter().map(|(n, v)| (*n, v.to_string())).collect())
    }

    #[test]
    fn matches_like_url_pattern() {
        assert_eq!(run("/", "/"), Some(vec![]));
        assert_eq!(run("/", "/x"), None);
        assert_eq!(run("/channels/@me", "/channels/@me"), Some(vec![]));
        assert_eq!(run("/channels/:guildId", "/channels/12"), Some(vec![("guildId", "12".into())]));
        assert_eq!(run("/channels/:guildId", "/channels/"), None);
        assert_eq!(run("/channels/:guildId", "/channels/1/2"), None);
        let threads = "/channels/:g/:c/threads/:t/:m?";
        assert_eq!(run(threads, "/channels/1/2/threads/3").map(|p| p.len()), Some(3));
        assert_eq!(run(threads, "/channels/1/2/threads/3/4").map(|p| p.len()), Some(4));
        assert_eq!(run(threads, "/channels/1/2/threads/3/"), None);
        assert_eq!(run(threads, "/channels/1/2/other/3"), None);
    }
}
