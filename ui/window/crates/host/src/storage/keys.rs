// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/state/AppStorageKeys.ts, LegacyAppStorageKeyMap.ts and PrebootMirror.ts

//! Which names are kept for the whole computer, which per account, and which must also stand in `localStorage`.

pub const ACCESSIBILITY: &str = "Accessibility";
pub const ACCOUNT_KEYBINDS: &str = "AccountKeybinds";
pub(super) const ACCOUNT_RESET_KEPT_KEYS: &str = "fluxer:internal:account-reset-kept-keys";
pub const ACCOUNT_THEME: &str = "AccountTheme";
pub const ACCOUNT_THEME_MODE: &str = "AccountThemeMode";
pub const AUTH_ACCOUNT_KEY: &str = "fluxer:auth:active-account-key";
pub const AUTH_DESKTOP_CLIENT_INTRO_COMPLETED: &str = "fluxer:auth:desktop-client-intro:completed";
pub const AUTH_DESKTOP_CLIENT_PERMISSIONS_SKIPPED: &str = "fluxer:auth:desktop-client-intro:permissions-skipped";
pub const AUTH_DESKTOP_CLIENT_PREFERENCES_SEEN: &str = "fluxer:auth:desktop-client-intro:preferences-seen";
pub const AUTH_DESKTOP_CLIENT_WELCOME_SEEN: &str = "fluxer:auth:desktop-client-intro:welcome-seen";
pub const AUTH_SESSION_TOKEN: &str = "token";
pub const AUTH_SESSION_USER_ID: &str = "userId";
pub(super) const DELETED_KEYS: &str = "fluxer:internal:deleted-keys";
pub const I18N_CHOSEN_LOCALE: &str = "fluxer:i18n:chosen-locale";
pub const INSTALLATION_THEME: &str = "InstallationTheme";
pub const MESSAGING_DRAFTS: &str = "Drafts";
pub const MESSAGING_MESSAGE_EDIT: &str = "MessageEdit";
pub const NOTIFICATION: &str = "Notification";
pub const QUICK_CSS_EDITOR_HISTORY: &str = "QuickCssEditor:history:v1";
pub const QUICK_CSS_EDITOR_PANEL_LAYOUT: &str = "QuickCssEditor:panelLayout";
pub const QUICK_CSS_EDITOR_PLACEMENT: &str = "QuickCssEditor:placement";
pub const QUICK_CSS_EDITOR_PREFERENCES: &str = "QuickCssEditor:preferences";
pub const SSO_PENDING_CONTEXT_PREFIX: &str = "fluxer:sso:pending-context";
pub const THEME: &str = "Theme";
pub const THEME_LIBRARY_ACCOUNT_ENABLED_IDS: &str = "fluxer:theme-library:account-enabled-ids";
pub const THEME_LIBRARY_ENABLED_IDS: &str = "fluxer:theme-library:enabled-ids";
pub const THEME_LIBRARY_FOLDERS: &str = "fluxer:theme-library:folders";
pub const THEME_LIBRARY_LOCAL_FILES: &str = "fluxer:theme-library:local-files";
pub const THEME_LIBRARY_MIGRATED: &str = "fluxer:theme-library:migrated-to-app-storage";
pub const THEME_LIBRARY_THEMES: &str = "fluxer:theme-library:themes";
pub const THEME_PREBOOT_MIRROR: &str = "theme";
pub const THEME_PROFILES_MIGRATED: &str = "ThemeProfiles:migrated:v1";
pub const UI_CHANNEL_PINS_POPOUT_SIZE: &str = "fluxer:ui:channel-pins-popout-size";
pub const UI_EXPRESSION_PICKER_SIZE: &str = "fluxer:ui:expression-picker-size";
pub const UI_INBOX_OTHER_ACCOUNTS_COLLAPSED: &str = "fluxer:ui:inbox-other-accounts-collapsed";
pub const UI_INCOMING_CALL_ANCHOR: &str = "fluxer:ui:incoming-call-anchor";
pub const UI_INCOMING_CALL_POSITION: &str = "fluxer:ui:incoming-call-position";
pub const UI_INBOX_POPOUT_SIZE: &str = "fluxer:ui:inbox-popout-size";
pub const UI_SIDEBAR_WIDTH: &str = "fluxer:ui:sidebar-width";
pub const VOICE_SETTINGS: &str = "VoiceSettings";
pub const WINDOWS_FONT: &str = "WindowsFont";

pub const ZOOM_PREBOOT_MIRROR: &str = "fluxer:accessibility:zoom-preboot";
pub const GATEWAY_PREBOOT_SESSION: &str = "fluxer:gateway:preboot:session";
pub const SHELL_HINT: &str = "fluxer:ui:shell-hint";
pub const AUTH_SHELL_HINT: &str = "fluxer:ui:auth-shell-hint";
pub const PREBOOT_NETWORK_HINT: &str = "fluxer:preboot:network";
pub(super) const LEGACY_MIGRATION_MARKER: &str = "fluxer:migration:legacy-app-storage";

const GLOBAL: &[&str] = &[
    ACCOUNT_KEYBINDS,
    AUTH_ACCOUNT_KEY,
    AUTH_DESKTOP_CLIENT_INTRO_COMPLETED,
    AUTH_DESKTOP_CLIENT_PERMISSIONS_SKIPPED,
    AUTH_DESKTOP_CLIENT_PREFERENCES_SEEN,
    AUTH_DESKTOP_CLIENT_WELCOME_SEEN,
    AUTH_SESSION_TOKEN,
    AUTH_SESSION_USER_ID,
    I18N_CHOSEN_LOCALE,
    QUICK_CSS_EDITOR_HISTORY,
    QUICK_CSS_EDITOR_PANEL_LAYOUT,
    QUICK_CSS_EDITOR_PLACEMENT,
    QUICK_CSS_EDITOR_PREFERENCES,
    INSTALLATION_THEME,
    THEME_LIBRARY_ENABLED_IDS,
    THEME_LIBRARY_FOLDERS,
    THEME_LIBRARY_LOCAL_FILES,
    THEME_LIBRARY_MIGRATED,
    THEME_LIBRARY_THEMES,
    THEME_PROFILES_MIGRATED,
    UI_INBOX_OTHER_ACCOUNTS_COLLAPSED,
    UI_INCOMING_CALL_ANCHOR,
    UI_INCOMING_CALL_POSITION,
    WINDOWS_FONT,
];

/// Only in `localStorage`.
pub(super) const RAW_ONLY: &[&str] = &[
    AUTH_SESSION_TOKEN,
    AUTH_SESSION_USER_ID,
    GATEWAY_PREBOOT_SESSION,
    ZOOM_PREBOOT_MIRROR,
    "runtimeConfig",
    "AccountManager",
];

/// Also in `localStorage`, because the page needs them before the database is open or must not lose them when it closes.
pub(super) const RAW_MIRRORED: &[&str] = &[
    AUTH_ACCOUNT_KEY,
    AUTH_SESSION_TOKEN,
    AUTH_SESSION_USER_ID,
    THEME_PREBOOT_MIRROR,
    ZOOM_PREBOOT_MIRROR,
    GATEWAY_PREBOOT_SESSION,
    SHELL_HINT,
    AUTH_SHELL_HINT,
    PREBOOT_NETWORK_HINT,
    "pip_corner",
    "pip_width",
    "SoftwareEncoderWarning_neverShowAgain",
    ACCESSIBILITY,
    ACCOUNT_THEME,
    MESSAGING_DRAFTS,
    MESSAGING_MESSAGE_EDIT,
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kept {
    /// For the whole computer.
    Global,
    /// A setting of the account.
    Account,
    /// Something the account did or wrote.
    Content,
}
use Kept::{Account, Content, Global};

/// The names from before there was a database.
#[rustfmt::skip]
const LEGACY: &[(&str, Kept)] = &[
    ("Theme", Global), ("Drafts", Content), ("SelectedGuild", Content), ("SelectedChannel", Content),
    ("VoiceSettings", Global), ("LocalVoiceState", Global), ("VoiceSessionRestore", Global), ("Notification", Account),
    ("Inbox", Content), ("Location", Content), ("GuildFolderExpanded", Account), ("SearchHistory", Content),
    ("ChannelFrecencyLocal", Content), ("GuildMatureContentAgreeLocal", Content), ("ThreadPanelWidth", Content),
    ("SearchEngine", Account), ("ReverseImageSearch", Account), ("Slowmode", Account), ("Translation", Account),
    ("Keybind", Global), ("ParticipantVolume", Global), ("StreamAudioPrefs", Global), ("EntranceSoundListenerPrefs", Global),
    ("NewDeviceMonitoring", Global), ("AudioVolume", Global), ("VideoVolume", Global), ("MobileLayout", Global),
    ("MacPermissions", Global), ("DeveloperMode", Global), ("DeveloperOptions", Global), ("StreamerMode", Global),
    ("theme", Global), ("locale", Global), ("debugLoggingEnabled", Global), ("SkeletonLayoutMemory", Global),
    ("MessageEdit", Content), ("TrustedDomain", Content), ("ChannelFrecencyThreadGuilds", Content),
    ("SoftwareEncoderWarning_neverShowAgain", Global), ("pip_corner", Global), ("pip_width", Global),
    ("incoming_call_overlay_position", Global), ("compact_voice_call_heights", Global), ("voice_focus_members_row", Global),
    ("member_list_default_hidden_channel_overrides", Content),
    ("AdvancedSettings:unreadBadgeCustomizationEnabled", Account), ("AdvancedSettings:keepAttachmentsOnEmptyMessageEdit", Account),
    ("AdvancedSettings:expressionCloneShortcutsEnabled", Account), ("UserSettings:syncedPreferencesLocal", Account),
    ("ThemeStudio:section", Global), ("ThemeStudio:expandedGroups", Global), ("ThemeStudio:librarySplit", Global),
    ("Keybind:globalDefaultMigration:v1", Global), ("Keybind:builtinDisableMarkerMigration:v1", Global), ("Keybind:ctrlAltDefaults:v1", Global),
    ("fluxer.lastPushEndpoint", Global), ("fluxer:media:volume", Global), ("fluxer:media:muted", Global),
    ("fluxer:media:playbackRate", Global), ("fluxer:media_player:playback-rate", Global), ("fluxer:media_caps:v2", Global),
    ("fluxer:media_player:volume", Content), ("fluxer:media_player:muted", Content), ("fluxer:media:playbackRates", Content),
    (UI_SIDEBAR_WIDTH, Content), (UI_EXPRESSION_PICKER_SIZE, Content), (UI_INBOX_POPOUT_SIZE, Content), (UI_CHANNEL_PINS_POPOUT_SIZE, Content),
    (ACCESSIBILITY, Account), ("Accessibility:zoomLevel", Global), ("Accessibility:customThemeCss", Account),
    ("Accessibility:customThemeCssSyncAcrossDevices", Account), ("Accessibility:motion", Account), ("Accessibility:videoSeekPreviewThumbnails", Account),
];

/// These may be followed by `:` and a user id.
const LEGACY_PER_USER: &[&str] = &["Accessibility:showNeko", "Accessibility:keepNekoStill", "Accessibility:pinNekoToTextarea"];
const LEGACY_PREFIX: &str = "fluxer_scheduled_maintenance_dismissed:";

fn legacy(key: &str) -> Option<Kept> {
    if let Some((_, kept)) = LEGACY.iter().find(|(name, _)| *name == key) {
        return Some(*kept);
    }
    let of_user = |prefix: &&str| key.strip_prefix(*prefix).is_some_and(|rest| rest.is_empty() || (rest.starts_with(':') && rest.len() > 1));
    if LEGACY_PER_USER.iter().any(of_user) {
        return Some(Account);
    }
    (key.starts_with(LEGACY_PREFIX) && key.len() > LEGACY_PREFIX.len()).then_some(Content)
}

pub(super) fn is_global(key: &str) -> bool {
    let sso = || key.strip_prefix(SSO_PENDING_CONTEXT_PREFIX).is_some_and(|rest| rest.starts_with(':'));
    GLOBAL.contains(&key) || sso() || legacy(key) == Some(Global)
}

pub(super) fn is_content(key: &str) -> bool {
    legacy(key) == Some(Content)
}

/// Every exact name from before the database that belongs to an account.
pub(super) fn legacy_of_account() -> impl Iterator<Item = &'static str> {
    LEGACY.iter().filter(|(_, kept)| *kept != Global).map(|(name, _)| *name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scopes() {
        assert!(is_global("VoiceSettings") && is_global("WindowsFont") && is_global("fluxer:sso:pending-context:abc"));
        assert!(!is_global("SelectedGuild") && !is_global("EmojiPickerPendingUses") && !is_global("fluxer:sso:pending-context"));
        assert!(is_content("Drafts") && is_content("fluxer_scheduled_maintenance_dismissed:1") && !is_content("Notification"));
        assert_eq!(legacy("Accessibility:showNeko:12"), Some(Account));
        assert_eq!((legacy("Accessibility:showNeko:"), legacy("Accessibility:showNekos")), (None, None));
    }
}
