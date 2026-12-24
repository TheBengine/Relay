// SPDX-License-Identifier: AGPL-3.0-or-later

//! Against what the source answers: `fixtures/rules.json` was written by running its functions.

use super::*;
use serde_json::Value;

#[test]
fn pictures_as_in_the_source() {
    use assets::{Animated, Asset::*};
    let rules: Value = serde_json::from_str(include_str!("../../fixtures/rules.json")).unwrap();
    let kinds = [
        ("avatar", Avatar),
        ("guild_icon", GuildIcon),
        ("banner", Banner),
        ("splash", Splash),
        ("embed_splash", EmbedSplash),
        ("sign_in_backdrop", SignInBackdrop),
        ("role_icon", RoleIcon),
        ("emoji", Emoji),
        ("sticker", Sticker),
        ("attachment", Attachment),
    ];
    assert_eq!(rules["assets"].as_object().unwrap().len(), kinds.len());
    for (name, kind) in kinds {
        let policy = kind.policy();
        let animated = match policy.animated {
            Animated::Never => "never",
            Animated::Always => "always",
            Animated::Premium => "premium",
        };
        let (least, most) = policy.sides.unwrap_or_default();
        let got = serde_json::json!([
            kind.accept(true),
            kind.accept(false),
            animated,
            policy.max_bytes,
            least,
            most
        ]);
        assert_eq!(got, rules["assets"][name], "{name}");
    }
    assert!(Avatar.allows(".JPG") && Avatar.allows("webp") && !RoleIcon.allows("gif"));
}
