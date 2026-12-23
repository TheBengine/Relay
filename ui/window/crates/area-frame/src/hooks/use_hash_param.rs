// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useHashParam.ts

use view::prelude::*;

pub fn read_hash_param(hash: &str, param_name: &str) -> Option<Str> {
    Some(hash.strip_prefix('#')?.strip_prefix(param_name)?.strip_prefix('=')?.to_string().into())
}
fn read(param_name: &str) -> Option<Str> {
    read_hash_param(&dom::window().location().hash().unwrap_or_default(), param_name)
}

pub fn use_hash_param(param_name: &'static str) -> Option<Str> {
    let value = use_state(|| read(param_name));
    use_effect(param_name, move || {
        Listener::new(&dom::window(), "hashchange", move |_: web::Event| value.set(read(param_name)))
    });
    value.get()
}

#[cfg(test)]
mod tests {
    use super::read_hash_param;

    #[test]
    fn reads_only_its_own() {
        assert_eq!(read_hash_param("#token=a=b", "token").as_deref(), Some("a=b"));
        assert_eq!(read_hash_param("#token=", "token").as_deref(), Some(""));
        assert_eq!(read_hash_param("#tokens=1", "token"), None);
        assert_eq!(read_hash_param("", "token"), None);
    }
}
