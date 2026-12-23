// SPDX-License-Identifier: AGPL-3.0-or-later
// From packages/constants/src/AssetFormatPolicy.ts

//! Which pictures can be uploaded where.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asset {
    Avatar,
    GuildIcon,
    Banner,
    Splash,
    EmbedSplash,
    SignInBackdrop,
    RoleIcon,
    Emoji,
    Sticker,
    Attachment,
}

/// When a picture may move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Animated {
    Never,
    Always,
    Premium,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    /// Extensions, `jpg` as `jpeg`.
    pub upload: &'static [&'static str],
    pub animated: Animated,
    pub max_bytes: u32,
    /// The least and the most of each side.
    pub sides: Option<(u32, u32)>,
}

const ALL: &[&str] = &["png", "jpeg", "webp", "gif", "apng", "avif", "heic", "heif", "jxl", "svg"];
const STILL: &[&str] = &["png", "jpeg", "webp", "avif", "heic", "heif", "jxl", "svg"];
const COMMON: &[&str] = &["png", "jpeg", "webp", "avif"];
const STICKER: &[&str] = &["png", "jpeg", "apng", "gif", "webp", "avif", "svg"];
const KIB: u32 = 1024;
const MIB: u32 = 1024 * KIB;

fn mime(extension: &str) -> String {
    match extension {
        "svg" => "image/svg+xml".into(),
        other => format!("image/{other}"),
    }
}
fn shown(extension: &str) -> String {
    if extension == "webp" {
        "WebP".into()
    } else {
        extension.to_uppercase()
    }
}

impl Asset {
    pub const fn policy(self) -> Policy {
        use Animated::*;
        let (upload, animated, max_bytes, sides) = match self {
            Asset::Avatar | Asset::GuildIcon => (ALL, Premium, 10 * MIB, Some((128, 1024))),
            Asset::Banner => (ALL, Premium, 10 * MIB, Some((480, 2400))),
            Asset::Splash | Asset::EmbedSplash => (STILL, Never, 10 * MIB, Some((480, 2400))),
            Asset::SignInBackdrop => (COMMON, Never, 4 * MIB, Some((480, 2400))),
            Asset::RoleIcon => (COMMON, Never, 256 * KIB, Some((32, 1024))),
            Asset::Emoji => (ALL, Always, 512 * KIB, Some((32, 512))),
            Asset::Sticker => (STICKER, Always, 512 * KIB, Some((128, 512))),
            Asset::Attachment => (ALL, Always, 500 * MIB, None),
        };
        Policy { upload, animated, max_bytes, sides }
    }

    fn upload(self, animated_allowed: bool) -> impl Iterator<Item = &'static str> + Clone {
        let moving = |extension: &str| matches!(extension, "gif" | "apng");
        self.policy().upload.iter().copied().filter(move |extension| animated_allowed || !moving(extension))
    }

    /// For `<input type="file" accept>`: `getAcceptString`.
    pub fn accept(self, animated_allowed: bool) -> String {
        let extensions = self.upload(animated_allowed);
        extensions.clone().map(|name| format!(".{name}")).chain(extensions.map(mime)).collect::<Vec<_>>().join(",")
    }

    /// PNG, JPEG, WebP: `formatAssetUploadExtensions`.
    pub fn upload_names(self, animated_allowed: bool) -> String {
        self.upload(animated_allowed).map(shown).collect::<Vec<_>>().join(", ")
    }

    /// The same as png, jpeg, webp (`labelStyle: 'extension'`).
    pub fn upload_extensions(self, animated_allowed: bool) -> String {
        self.upload(animated_allowed).collect::<Vec<_>>().join(", ")
    }

    /// `formatKnownAnimatedAssetExtensions`
    pub fn moving_names(self) -> String {
        let known = ["gif", "apng", "webp"].into_iter().filter(|name| self.policy().upload.contains(name));
        known.map(shown).collect::<Vec<_>>().join(", ")
    }

    /// `isExtensionAllowed`, with or without the dot.
    pub fn allows(self, extension: &str) -> bool {
        let extension = extension.to_lowercase();
        let extension = extension.strip_prefix('.').unwrap_or(&extension);
        self.policy().upload.contains(&if extension == "jpg" { "jpeg" } else { extension })
    }
}
