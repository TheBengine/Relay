// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/config/I18nDisplayConstants.ts

//! Names that are not translated.

pub use super::product_constants::PRODUCT_NAME;
pub const PRODUCT_LABS_COMMUNITY_NAME: &str = "Fluxer Labs";
pub const OPERATOR_PASS_NAME: &str = "Operator Pass";
pub const OPERATOR_PASS_SELLER_ADDRESS: &str = "c/o Embassy House, Östgötagatan 12, 116 25 Stockholm";
pub const DESKTOP_ENTRY_NAME: &str = "Fluxer";
pub const CANARY_DESKTOP_ENTRY_NAME: &str = "Fluxer Canary";
pub const PAYMENT_PROVIDER_NAME: &str = "Stripe";
pub const BLUESKY_PROVIDER_NAME: &str = "Bluesky";
pub const APP_STORE_NAME: &str = "App Store";
pub const GOOGLE_PLAY_NAME: &str = "Google Play";
pub const PIX_PAYMENT_METHOD: &str = "Pix";
pub const UPI_PAYMENT_METHOD: &str = "UPI";
pub const SUPPORT_EMAIL: &str = "support@fluxer.com";
pub const SUPPORT_EMAIL_MAILTO: &str = "mailto:support@fluxer.com";
pub const I18N_WEBLATE_DOMAIN: &str = "weblate.fluxer.tools";
pub const I18N_WEBLATE_URL: &str = "https://weblate.fluxer.tools";
pub const EXAMPLE_DOMAIN: &str = "example.com";
pub const EXAMPLE_URL: &str = "https://example.com";
pub const EXAMPLE_CALLBACK_URL: &str = "https://example.com/callback";
pub const EXAMPLE_EMAIL: &str = "name@example.com";
pub const EXAMPLE_PERSONAL_EMAIL: &str = "marty@example.com";
pub const EXAMPLE_REPORT_EMAIL: &str = "you@example.com";
pub const EXAMPLE_INVITE_CODE: &str = "abcDEF12";
pub const EXAMPLE_VERIFICATION_CODE: &str = "ABCD-1234";
pub const EXAMPLE_FLUXER_TAG: &str = "Marty_McFly";
pub const EXAMPLE_CUSTOM_URL_SLUG: &str = "your-custom-url";
pub const EXAMPLE_BOT_NAME: &str = "BotName";
pub const EXAMPLE_CHANNEL_NAME: &str = "new-channel";
pub const EXAMPLE_GENERAL_CHANNEL_NAME: &str = "general";
pub const EXAMPLE_USERNAME_MENTION: &str = "@username";
pub const VISIONARY_LIFETIME_BADGE_LABEL: &str = "Visionary #42";
pub const LINK_PREVIEW_EXAMPLE_URL: &str = "https://example.com";
pub const EXAMPLE_GIF_URLS: &str = "https://example.com/gif1.gif\nhttps://example.com/gif2.gif";
pub const THE_OTHER_PLATFORM_TEMPLATE_EXAMPLE_URL: &str = "https://discord.new/abcd1234";
pub const APP_STORE_URL: &str = "https://apps.apple.com/app/id6761338365";
pub const GOOGLE_PLAY_URL: &str = "https://play.google.com/store/apps/details?id=com.fluxer";
pub const FLUXER_DOCS_DOMAIN: &str = "fluxer.dev";
pub const FLUXER_DOCS_URL: &str = "https://fluxer.dev";
pub const YOUTUBE_PROVIDER_NAME: &str = "YouTube";
pub const EVERYONE_MENTION: &str = "@everyone";
pub const HERE_MENTION: &str = "@here";
pub const SILENT_MENTION: &str = "@silent";
pub const ROLE_MENTION: &str = "@role";
pub const ROLES_MENTION: &str = "@roles";
pub const RECENT_MENTIONS_RETENTION_DAYS: u32 = 7;
pub const SEND_MESSAGES_PERMISSION: &str = "SEND_MESSAGES";
pub const ATTACH_FILES_PERMISSION: &str = "ATTACH_FILES";
pub const ANIMATED_ICON_FEATURE: &str = "ANIMATED_ICON";
pub const ANIMATED_BANNER_FEATURE: &str = "ANIMATED_BANNER";
pub const STATIC_IMAGE_FORMATS: &str = "PNG, JPEG, WebP, AVIF, HEIC, HEIF, JXL, SVG";
pub const STATIC_IMAGE_WITH_AVIF_FORMATS: &str = "PNG, JPEG, WebP, AVIF, HEIC, HEIF, JXL, SVG";
pub const ANIMATED_IMAGE_FORMATS: &str = "PNG, JPEG, WebP, GIF, APNG, AVIF, HEIC, HEIF, JXL, SVG";
pub const ANIMATED_AVATAR_FORMATS: &str = "GIF, APNG, WebP";
pub const AVIF_FORMAT_LABEL: &str = "AVIF";
pub const BACKGROUND_MEDIA_MAX_SIZE_BYTES: u32 = 10 * 1024 * 1024;
pub const CUSTOM_SOUND_MAX_SIZE_BYTES: u32 = 2 * 1024 * 1024;
pub const AVATAR_RECOMMENDED_SIZE_LABEL: &str = "512×512px";
pub const BANNER_MINIMUM_SIZE_LABEL: &str = "680×240px";
pub const BANNER_ASPECT_RATIO_LABEL: &str = "17:6";
pub const WIDE_IMAGE_ASPECT_RATIO_LABEL: &str = "16:9";
pub const MFA_CODE_DIGIT_COUNT: u32 = 6;

pub fn desktop_download_url() -> &'static str {
    match super::config::release_channel() {
        "canary" => "https://canary.fluxer.com/download",
        _ => "https://fluxer.com/download",
    }
}
