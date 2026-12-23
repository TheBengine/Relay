// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils/section_registry/AccountSecuritySections.ts
// Written by scripts/settings_tables.mjs. Do not edit.

use crate::user::settings_utils::settings_visibility::should_show_claimed_account_settings;
use crate::user::settings_utils::settings_metadata::Section;

#[rustfmt::skip]
pub const ROWS: &[Section] = &[
    Section { id: "account", tab: "account_security", label: "Sign-in details", description: None, keywords: &["Account", "Email", "Mail", "Address", "Contact", "Password", "Credentials", "Login", "Change password"], is_advanced: false, audience: None, tags: &[], added_at: None, badges: &[], is_visible: Some(should_show_claimed_account_settings) },
    Section { id: "security", tab: "account_security", label: "Security", description: None, keywords: &["Password", "Credentials", "Login", "Security", "Change password", "2FA", "Two-factor", "MFA", "Authentication", "Authenticator", "TOTP", "OTP", "Backup codes", "Recovery", "Codes", "2FA backup", "Passkey", "Passkeys", "WebAuthn", "Passwordless", "Face ID", "Touch ID", "Biometric", "Biometrics", "Fingerprint", "Security key", "YubiKey", "Authorized apps", "Linked devices"], is_advanced: false, audience: None, tags: &[], added_at: None, badges: &[], is_visible: Some(should_show_claimed_account_settings) },
    Section { id: "blocked_users", tab: "account_security", label: "Blocked users", description: None, keywords: &["Blocked users"], is_advanced: false, audience: None, tags: &[], added_at: None, badges: &[], is_visible: Some(should_show_claimed_account_settings) },
];
