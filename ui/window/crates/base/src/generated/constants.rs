// SPDX-License-Identifier: AGPL-3.0-or-later
// Written by scripts/constants.mjs from packages/constants/src. Do not edit.
#![allow(clippy::unreadable_literal)]

/// `packages/constants/src/AccountConfigConstants.ts`
pub mod account_config_constants {
    pub mod account_cleanup_defaults {
        pub const SCHEDULED_DELETION_GRACE_MS: u32 = 86400000;
        pub const MIN_ACCOUNT_AGE_MS: u32 = 86400000;
        pub const UNCLAIMED_INACTIVE_DAYS: u32 = 90;
        pub const DOB_MISSING_INACTIVE_DAYS: u32 = 7;
        pub const INACTIVITY_DAYS: u32 = 730;
        pub const INACTIVITY_WARNING_LEAD_DAYS: u32 = 30;
        pub const MIN_INACTIVE_DAYS: u32 = 1;
        pub const MAX_INACTIVE_DAYS: u32 = 3650;
        pub const ENTRIES: &[(&str, u32)] = &[("SCHEDULED_DELETION_GRACE_MS", SCHEDULED_DELETION_GRACE_MS), ("MIN_ACCOUNT_AGE_MS", MIN_ACCOUNT_AGE_MS), ("UNCLAIMED_INACTIVE_DAYS", UNCLAIMED_INACTIVE_DAYS), ("DOB_MISSING_INACTIVE_DAYS", DOB_MISSING_INACTIVE_DAYS), ("INACTIVITY_DAYS", INACTIVITY_DAYS), ("INACTIVITY_WARNING_LEAD_DAYS", INACTIVITY_WARNING_LEAD_DAYS), ("MIN_INACTIVE_DAYS", MIN_INACTIVE_DAYS), ("MAX_INACTIVE_DAYS", MAX_INACTIVE_DAYS)];
    }
    pub mod claim_account_next_steps {
        pub const NONE: &str = "none";
        pub const CONFIRM_EMAIL: &str = "confirm_email";
        pub const ENTRIES: &[(&str, &str)] = &[("NONE", NONE), ("CONFIRM_EMAIL", CONFIRM_EMAIL)];
    }
    pub mod cleanup_modes {
        pub const OFF: &str = "off";
        pub const AFTER_INACTIVITY: &str = "after_inactivity";
        pub const ENTRIES: &[(&str, &str)] = &[("OFF", OFF), ("AFTER_INACTIVITY", AFTER_INACTIVITY)];
    }
    pub mod date_of_birth_policies {
        pub const OFF: &str = "off";
        pub const ASK: &str = "ask";
        pub const REQUIRE_NEW_ACCOUNTS: &str = "require_new_accounts";
        pub const REQUIRE_ALL: &str = "require_all";
        pub const ENTRIES: &[(&str, &str)] = &[("OFF", OFF), ("ASK", ASK), ("REQUIRE_NEW_ACCOUNTS", REQUIRE_NEW_ACCOUNTS), ("REQUIRE_ALL", REQUIRE_ALL)];
    }
    pub mod email_code_availability {
        pub const AVAILABLE: &str = "available";
        pub const IDENTITY_MODE_USERNAME: &str = "identity_mode_username";
        pub const DELIVERY_OFF: &str = "delivery_off";
        pub const NO_OWNED_EMAIL: &str = "no_owned_email";
        pub const ENTRIES: &[(&str, &str)] = &[("AVAILABLE", AVAILABLE), ("IDENTITY_MODE_USERNAME", IDENTITY_MODE_USERNAME), ("DELIVERY_OFF", DELIVERY_OFF), ("NO_OWNED_EMAIL", NO_OWNED_EMAIL)];
    }
    pub mod email_delivery_modes {
        pub const OFF: &str = "off";
        pub const SMTP: &str = "smtp";
        pub const ENTRIES: &[(&str, &str)] = &[("OFF", OFF), ("SMTP", SMTP)];
    }
    pub mod email_delivery_states {
        pub const ON: &str = "on";
        pub const OFF_USERNAME_MODE: &str = "off_username_mode";
        pub const OFF_DISABLED: &str = "off_disabled";
        pub const OFF_INCOMPLETE: &str = "off_incomplete";
        pub const ENTRIES: &[(&str, &str)] = &[("ON", ON), ("OFF_USERNAME_MODE", OFF_USERNAME_MODE), ("OFF_DISABLED", OFF_DISABLED), ("OFF_INCOMPLETE", OFF_INCOMPLETE)];
    }
    pub mod guild_join_gates {
        pub const OFF: &str = "off";
        pub const VISITS_CAPABLE: &str = "visits_capable";
        pub const ALWAYS: &str = "always";
        pub const ENTRIES: &[(&str, &str)] = &[("OFF", OFF), ("VISITS_CAPABLE", VISITS_CAPABLE), ("ALWAYS", ALWAYS)];
    }
    pub mod identifier_first_modes {
        pub const AUTO: &str = "auto";
        pub const ON: &str = "on";
        pub const OFF: &str = "off";
        pub const ENTRIES: &[(&str, &str)] = &[("AUTO", AUTO), ("ON", ON), ("OFF", OFF)];
    }
    pub mod instance_minimum_age_limits {
        pub const MIN: u32 = 13;
        pub const MAX: u32 = 99;
        pub const ENTRIES: &[(&str, u32)] = &[("MIN", MIN), ("MAX", MAX)];
    }
    pub mod instant_account_availability {
        pub const AVAILABLE: &str = "available";
        pub const DISABLED: &str = "disabled";
        pub const CAPTCHA_OFF: &str = "captcha_off";
        pub const REGISTRATION_CLOSED: &str = "registration_closed";
        pub const APPROVAL_REQUIRED: &str = "approval_required";
        pub const EMAIL_DOMAINS_RESTRICTED: &str = "email_domains_restricted";
        pub const ENTRIES: &[(&str, &str)] = &[("AVAILABLE", AVAILABLE), ("DISABLED", DISABLED), ("CAPTCHA_OFF", CAPTCHA_OFF), ("REGISTRATION_CLOSED", REGISTRATION_CLOSED), ("APPROVAL_REQUIRED", APPROVAL_REQUIRED), ("EMAIL_DOMAINS_RESTRICTED", EMAIL_DOMAINS_RESTRICTED)];
    }
    pub mod instant_account_limits {
        pub const MIN_POW_ESCALATION_PER_HOUR: u32 = 10;
        pub const MAX_POW_ESCALATION_PER_HOUR: u32 = 1000000;
        pub const DEFAULT_POW_ESCALATION_PER_HOUR: u32 = 2000;
        pub const ENTRIES: &[(&str, u32)] = &[("MIN_POW_ESCALATION_PER_HOUR", MIN_POW_ESCALATION_PER_HOUR), ("MAX_POW_ESCALATION_PER_HOUR", MAX_POW_ESCALATION_PER_HOUR), ("DEFAULT_POW_ESCALATION_PER_HOUR", DEFAULT_POW_ESCALATION_PER_HOUR)];
    }
    pub mod interaction_tier_modes {
        pub const LEGACY: &str = "legacy";
        pub const ENFORCED: &str = "enforced";
        pub const ENTRIES: &[(&str, &str)] = &[("LEGACY", LEGACY), ("ENFORCED", ENFORCED)];
    }
    pub mod last_session_cleanup_modes {
        pub const OFF: &str = "off";
        pub const AFTER_GRACE: &str = "after_grace";
        pub const ENTRIES: &[(&str, &str)] = &[("OFF", OFF), ("AFTER_GRACE", AFTER_GRACE)];
    }
    pub mod legacy_date_of_birth_enforcements {
        pub const OFF: &str = "off";
        pub const NEW_ACCOUNTS: &str = "new_accounts";
        pub const ALL: &str = "all";
        pub const ENTRIES: &[(&str, &str)] = &[("OFF", OFF), ("NEW_ACCOUNTS", NEW_ACCOUNTS), ("ALL", ALL)];
    }
    pub mod registration_modes {
        pub const OPEN: &str = "open";
        pub const APPROVAL: &str = "approval";
        pub const CLOSED: &str = "closed";
        pub const ENTRIES: &[(&str, &str)] = &[("OPEN", OPEN), ("APPROVAL", APPROVAL), ("CLOSED", CLOSED)];
    }
    pub mod verification_bases {
        pub const AUTO: &str = "auto";
        pub const CONFIRMED_EMAIL: &str = "confirmed_email";
        pub const LOCAL_CREDENTIAL: &str = "local_credential";
        pub const ENTRIES: &[(&str, &str)] = &[("AUTO", AUTO), ("CONFIRMED_EMAIL", CONFIRMED_EMAIL), ("LOCAL_CREDENTIAL", LOCAL_CREDENTIAL)];
    }
}

/// `packages/constants/src/AccountIdentityConstants.ts`
pub mod account_identity_constants {
    pub mod account_identity_decision_sources {
        pub const NEW_INSTANCE: &str = "new_instance";
        pub const EXISTING_INSTANCE: &str = "existing_instance";
        pub const SETUP: &str = "setup";
        pub const ENTRIES: &[(&str, &str)] = &[("NEW_INSTANCE", NEW_INSTANCE), ("EXISTING_INSTANCE", EXISTING_INSTANCE), ("SETUP", SETUP)];
    }
    pub mod account_identity_lock_reasons {
        pub const SETUP_CONFIGURED: &str = "setup_configured";
        pub const EXISTING_INSTANCE: &str = "existing_instance";
        pub const ADMIN_EXISTS: &str = "admin_exists";
        pub const ACCOUNTS_EXIST: &str = "accounts_exist";
        pub const ENTRIES: &[(&str, &str)] = &[("SETUP_CONFIGURED", SETUP_CONFIGURED), ("EXISTING_INSTANCE", EXISTING_INSTANCE), ("ADMIN_EXISTS", ADMIN_EXISTS), ("ACCOUNTS_EXIST", ACCOUNTS_EXIST)];
    }
    pub mod account_identity_modes {
        pub const EMAIL: &str = "email";
        pub const USERNAME: &str = "username";
        pub const ENTRIES: &[(&str, &str)] = &[("EMAIL", EMAIL), ("USERNAME", USERNAME)];
    }
    pub const DEFAULT_ACCOUNT_IDENTITY_MODE: &str = "email";
    pub mod tag_styles {
        pub const NONE: &str = "none";
        pub const RANDOM: &str = "random";
        pub const ENTRIES: &[(&str, &str)] = &[("NONE", NONE), ("RANDOM", RANDOM)];
    }
}

/// `packages/constants/src/AccountTierConstants.ts`
pub mod account_tier_constants {
    pub mod account_tiers {
        pub const UNCLAIMED: &str = "unclaimed";
        pub const UNVERIFIED: &str = "unverified";
        pub const VERIFIED: &str = "verified";
        pub const ENTRIES: &[(&str, &str)] = &[("UNCLAIMED", UNCLAIMED), ("UNVERIFIED", UNVERIFIED), ("VERIFIED", VERIFIED)];
    }
    pub mod account_verification_needs {
        pub const ADD_EMAIL: &str = "add_email";
        pub const CONFIRM_EMAIL: &str = "confirm_email";
        pub const SET_PASSWORD: &str = "password";
        pub const ENTRIES: &[(&str, &str)] = &[("ADD_EMAIL", ADD_EMAIL), ("CONFIRM_EMAIL", CONFIRM_EMAIL), ("SET_PASSWORD", SET_PASSWORD)];
    }
    pub mod local_credential_kinds {
        pub const NONE: &str = "none";
        pub const PASSWORD: &str = "password";
        pub const PASSKEY: &str = "passkey";
        pub const PASSWORD_AND_PASSKEY: &str = "password_and_passkey";
        pub const ENTRIES: &[(&str, &str)] = &[("NONE", NONE), ("PASSWORD", PASSWORD), ("PASSKEY", PASSKEY), ("PASSWORD_AND_PASSKEY", PASSWORD_AND_PASSKEY)];
    }
    pub mod purchase_blocked_reasons {
        pub const UNCLAIMED: &str = "unclaimed";
        pub const EMAIL_UNVERIFIED: &str = "email_unverified";
        pub const ENTRIES: &[(&str, &str)] = &[("UNCLAIMED", UNCLAIMED), ("EMAIL_UNVERIFIED", EMAIL_UNVERIFIED)];
    }
    pub mod tier_denial_errors {
        pub const ACCOUNT_VERIFICATION_REQUIRED: &str = "ACCOUNT_VERIFICATION_REQUIRED";
        pub const EMAIL_VERIFICATION_REQUIRED: &str = "EMAIL_VERIFICATION_REQUIRED";
        pub const DIRECT_MESSAGE_EMAIL_VERIFICATION_REQUIRED: &str = "DIRECT_MESSAGE_EMAIL_VERIFICATION_REQUIRED";
        pub const FRIEND_REQUEST_EMAIL_VERIFICATION_REQUIRED: &str = "FRIEND_REQUEST_EMAIL_VERIFICATION_REQUIRED";
        pub const GUILD_CREATION_EMAIL_VERIFICATION_REQUIRED: &str = "GUILD_CREATION_EMAIL_VERIFICATION_REQUIRED";
        pub const GUILD_EMAIL_VERIFICATION_REQUIRED: &str = "GUILD_EMAIL_VERIFICATION_REQUIRED";
        pub const GUILD_VERIFICATION_REQUIRED: &str = "GUILD_VERIFICATION_REQUIRED";
        pub const MFA_EMAIL_VERIFICATION_REQUIRED: &str = "MFA_EMAIL_VERIFICATION_REQUIRED";
        pub const POLL_VOTE_EMAIL_VERIFICATION_REQUIRED: &str = "POLL_VOTE_EMAIL_VERIFICATION_REQUIRED";
        pub const PROFILE_EMAIL_VERIFICATION_REQUIRED: &str = "PROFILE_EMAIL_VERIFICATION_REQUIRED";
        pub const REACTION_EMAIL_VERIFICATION_REQUIRED: &str = "REACTION_EMAIL_VERIFICATION_REQUIRED";
        pub const REPORT_EMAIL_VERIFICATION_REQUIRED: &str = "REPORT_EMAIL_VERIFICATION_REQUIRED";
        pub const UNCLAIMED_ACCOUNT_CANNOT_ACCEPT_FRIEND_REQUESTS: &str = "UNCLAIMED_ACCOUNT_CANNOT_ACCEPT_FRIEND_REQUESTS";
        pub const UNCLAIMED_ACCOUNT_CANNOT_ADD_REACTIONS: &str = "UNCLAIMED_ACCOUNT_CANNOT_ADD_REACTIONS";
        pub const UNCLAIMED_ACCOUNT_CANNOT_CREATE_APPLICATIONS: &str = "UNCLAIMED_ACCOUNT_CANNOT_CREATE_APPLICATIONS";
        pub const UNCLAIMED_ACCOUNT_CANNOT_CREATE_GUILDS: &str = "UNCLAIMED_ACCOUNT_CANNOT_CREATE_GUILDS";
        pub const UNCLAIMED_ACCOUNT_CANNOT_JOIN_GROUP_DMS: &str = "UNCLAIMED_ACCOUNT_CANNOT_JOIN_GROUP_DMS";
        pub const UNCLAIMED_ACCOUNT_CANNOT_JOIN_ONE_ON_ONE_VOICE_CALLS: &str = "UNCLAIMED_ACCOUNT_CANNOT_JOIN_ONE_ON_ONE_VOICE_CALLS";
        pub const UNCLAIMED_ACCOUNT_CANNOT_JOIN_VOICE_CHANNELS: &str = "UNCLAIMED_ACCOUNT_CANNOT_JOIN_VOICE_CHANNELS";
        pub const UNCLAIMED_ACCOUNT_CANNOT_SEND_DIRECT_MESSAGES: &str = "UNCLAIMED_ACCOUNT_CANNOT_SEND_DIRECT_MESSAGES";
        pub const UNCLAIMED_ACCOUNT_CANNOT_SEND_FRIEND_REQUESTS: &str = "UNCLAIMED_ACCOUNT_CANNOT_SEND_FRIEND_REQUESTS";
        pub const UNCLAIMED_ACCOUNT_CANNOT_SEND_MESSAGES: &str = "UNCLAIMED_ACCOUNT_CANNOT_SEND_MESSAGES";
        pub const UNCLAIMED_ACCOUNT_CANNOT_SUBMIT_REPORTS: &str = "UNCLAIMED_ACCOUNT_CANNOT_SUBMIT_REPORTS";
        pub const UNCLAIMED_ACCOUNT_CANNOT_VOTE: &str = "UNCLAIMED_ACCOUNT_CANNOT_VOTE";
        pub const UNCLAIMED_ACCOUNTS_CAN_ONLY_SET_EMAIL_VIA_TOKEN: &str = "UNCLAIMED_ACCOUNTS_CAN_ONLY_SET_EMAIL_VIA_TOKEN";
        pub const ENTRIES: &[(&str, &str)] = &[("ACCOUNT_VERIFICATION_REQUIRED", ACCOUNT_VERIFICATION_REQUIRED), ("EMAIL_VERIFICATION_REQUIRED", EMAIL_VERIFICATION_REQUIRED), ("DIRECT_MESSAGE_EMAIL_VERIFICATION_REQUIRED", DIRECT_MESSAGE_EMAIL_VERIFICATION_REQUIRED), ("FRIEND_REQUEST_EMAIL_VERIFICATION_REQUIRED", FRIEND_REQUEST_EMAIL_VERIFICATION_REQUIRED), ("GUILD_CREATION_EMAIL_VERIFICATION_REQUIRED", GUILD_CREATION_EMAIL_VERIFICATION_REQUIRED), ("GUILD_EMAIL_VERIFICATION_REQUIRED", GUILD_EMAIL_VERIFICATION_REQUIRED), ("GUILD_VERIFICATION_REQUIRED", GUILD_VERIFICATION_REQUIRED), ("MFA_EMAIL_VERIFICATION_REQUIRED", MFA_EMAIL_VERIFICATION_REQUIRED), ("POLL_VOTE_EMAIL_VERIFICATION_REQUIRED", POLL_VOTE_EMAIL_VERIFICATION_REQUIRED), ("PROFILE_EMAIL_VERIFICATION_REQUIRED", PROFILE_EMAIL_VERIFICATION_REQUIRED), ("REACTION_EMAIL_VERIFICATION_REQUIRED", REACTION_EMAIL_VERIFICATION_REQUIRED), ("REPORT_EMAIL_VERIFICATION_REQUIRED", REPORT_EMAIL_VERIFICATION_REQUIRED), ("UNCLAIMED_ACCOUNT_CANNOT_ACCEPT_FRIEND_REQUESTS", UNCLAIMED_ACCOUNT_CANNOT_ACCEPT_FRIEND_REQUESTS), ("UNCLAIMED_ACCOUNT_CANNOT_ADD_REACTIONS", UNCLAIMED_ACCOUNT_CANNOT_ADD_REACTIONS), ("UNCLAIMED_ACCOUNT_CANNOT_CREATE_APPLICATIONS", UNCLAIMED_ACCOUNT_CANNOT_CREATE_APPLICATIONS), ("UNCLAIMED_ACCOUNT_CANNOT_CREATE_GUILDS", UNCLAIMED_ACCOUNT_CANNOT_CREATE_GUILDS), ("UNCLAIMED_ACCOUNT_CANNOT_JOIN_GROUP_DMS", UNCLAIMED_ACCOUNT_CANNOT_JOIN_GROUP_DMS), ("UNCLAIMED_ACCOUNT_CANNOT_JOIN_ONE_ON_ONE_VOICE_CALLS", UNCLAIMED_ACCOUNT_CANNOT_JOIN_ONE_ON_ONE_VOICE_CALLS), ("UNCLAIMED_ACCOUNT_CANNOT_JOIN_VOICE_CHANNELS", UNCLAIMED_ACCOUNT_CANNOT_JOIN_VOICE_CHANNELS), ("UNCLAIMED_ACCOUNT_CANNOT_SEND_DIRECT_MESSAGES", UNCLAIMED_ACCOUNT_CANNOT_SEND_DIRECT_MESSAGES), ("UNCLAIMED_ACCOUNT_CANNOT_SEND_FRIEND_REQUESTS", UNCLAIMED_ACCOUNT_CANNOT_SEND_FRIEND_REQUESTS), ("UNCLAIMED_ACCOUNT_CANNOT_SEND_MESSAGES", UNCLAIMED_ACCOUNT_CANNOT_SEND_MESSAGES), ("UNCLAIMED_ACCOUNT_CANNOT_SUBMIT_REPORTS", UNCLAIMED_ACCOUNT_CANNOT_SUBMIT_REPORTS), ("UNCLAIMED_ACCOUNT_CANNOT_VOTE", UNCLAIMED_ACCOUNT_CANNOT_VOTE), ("UNCLAIMED_ACCOUNTS_CAN_ONLY_SET_EMAIL_VIA_TOKEN", UNCLAIMED_ACCOUNTS_CAN_ONLY_SET_EMAIL_VIA_TOKEN)];
    }
    pub mod tier_exemptions {
        pub const GUILD_OWNER: &str = "guild_owner";
        pub const ENTRIES: &[(&str, &str)] = &[("GUILD_OWNER", GUILD_OWNER)];
    }
    pub mod tier_gated_actions {
        pub const MESSAGE: &str = "message";
        pub const TYPING: &str = "typing";
        pub const REACTION: &str = "reaction";
        pub const POLL_VOTE: &str = "poll_vote";
        pub const DIRECT_MESSAGE: &str = "direct_message";
        pub const DIRECT_MESSAGE_OPEN: &str = "direct_message_open";
        pub const GROUP_DM: &str = "group_dm";
        pub const FRIEND_REQUEST: &str = "friend_request";
        pub const FRIEND_ACCEPT: &str = "friend_accept";
        pub const INVITE_CREATE: &str = "invite_create";
        pub const GUILD_JOIN: &str = "guild_join";
        pub const GUILD_CREATE: &str = "guild_create";
        pub const VOICE: &str = "voice";
        pub const CALL: &str = "call";
        pub const GROUP_CALL: &str = "group_call";
        pub const THREAD_JOIN: &str = "thread_join";
        pub const CHANNEL_FOLLOW: &str = "channel_follow";
        pub const OWNERSHIP_TRANSFER: &str = "ownership_transfer";
        pub const APPLICATION_CREATE: &str = "application_create";
        pub const GIFT_REDEEM: &str = "gift_redeem";
        pub const PROFILE_CUSTOMIZE: &str = "profile_customize";
        pub const REPORT: &str = "report";
        pub const MFA: &str = "mfa";
        pub const GUILD_VERIFICATION: &str = "guild_verification";
        pub const ENTRIES: &[(&str, &str)] = &[("MESSAGE", MESSAGE), ("TYPING", TYPING), ("REACTION", REACTION), ("POLL_VOTE", POLL_VOTE), ("DIRECT_MESSAGE", DIRECT_MESSAGE), ("DIRECT_MESSAGE_OPEN", DIRECT_MESSAGE_OPEN), ("GROUP_DM", GROUP_DM), ("FRIEND_REQUEST", FRIEND_REQUEST), ("FRIEND_ACCEPT", FRIEND_ACCEPT), ("INVITE_CREATE", INVITE_CREATE), ("GUILD_JOIN", GUILD_JOIN), ("GUILD_CREATE", GUILD_CREATE), ("VOICE", VOICE), ("CALL", CALL), ("GROUP_CALL", GROUP_CALL), ("THREAD_JOIN", THREAD_JOIN), ("CHANNEL_FOLLOW", CHANNEL_FOLLOW), ("OWNERSHIP_TRANSFER", OWNERSHIP_TRANSFER), ("APPLICATION_CREATE", APPLICATION_CREATE), ("GIFT_REDEEM", GIFT_REDEEM), ("PROFILE_CUSTOMIZE", PROFILE_CUSTOMIZE), ("REPORT", REPORT), ("MFA", MFA), ("GUILD_VERIFICATION", GUILD_VERIFICATION)];
    }
}

/// `packages/constants/src/AdminACLs.ts`
pub mod admin_ac_ls {
    pub mod admin_ac_ls {
        pub const WILDCARD: &str = "*";
        pub const ACL_SET_USER: &str = "acl:set:user";
        pub const ADMIN_API_KEY_MANAGE: &str = "admin_api_key:manage";
        pub const APPLICATION_LOOKUP: &str = "application:lookup";
        pub const APPLICATION_LIST_BY_OWNER: &str = "application:list:by_owner";
        pub const APPLICATION_TRANSFER_OWNERSHIP: &str = "application:transfer_ownership";
        pub const ARCHIVE_TRIGGER_GUILD: &str = "archive:trigger:guild";
        pub const ARCHIVE_TRIGGER_USER: &str = "archive:trigger:user";
        pub const ARCHIVE_VIEW_ALL: &str = "archive:view_all";
        pub const ASSET_PURGE: &str = "asset:purge";
        pub const AUDIT_LOG_VIEW: &str = "audit_log:view";
        pub const AUTHENTICATE: &str = "admin:authenticate";
        pub const JOBS_VIEW: &str = "jobs:view";
        pub const JOBS_CANCEL: &str = "jobs:cancel";
        pub const BADGE_CREATE: &str = "badge:create";
        pub const BADGE_DELETE: &str = "badge:delete";
        pub const BADGE_LIST: &str = "badge:list";
        pub const BADGE_UPDATE: &str = "badge:update";
        pub const BAN_EMAIL_ADD: &str = "ban:email:add";
        pub const BAN_EMAIL_CHECK: &str = "ban:email:check";
        pub const BAN_EMAIL_REMOVE: &str = "ban:email:remove";
        pub const BAN_PHRASE_ADD: &str = "ban:phrase:add";
        pub const BAN_PHRASE_CHECK: &str = "ban:phrase:check";
        pub const BAN_PHRASE_REMOVE: &str = "ban:phrase:remove";
        pub const BAN_IP_ADD: &str = "ban:ip:add";
        pub const BAN_IP_CHECK: &str = "ban:ip:check";
        pub const BAN_IP_REMOVE: &str = "ban:ip:remove";
        pub const BAN_URL_ADD: &str = "ban:url:add";
        pub const BAN_URL_CHECK: &str = "ban:url:check";
        pub const BAN_URL_REMOVE: &str = "ban:url:remove";
        pub const BAN_URL_DOMAIN_ADD: &str = "ban:url_domain:add";
        pub const BAN_URL_DOMAIN_CHECK: &str = "ban:url_domain:check";
        pub const BAN_URL_DOMAIN_REMOVE: &str = "ban:url_domain:remove";
        pub const BAN_FILE_SHA_ADD: &str = "ban:file_sha:add";
        pub const BAN_FILE_SHA_CHECK: &str = "ban:file_sha:check";
        pub const BAN_FILE_SHA_REMOVE: &str = "ban:file_sha:remove";
        pub const BAN_AVATAR_HASH_ADD: &str = "ban:avatar_hash:add";
        pub const BAN_AVATAR_HASH_CHECK: &str = "ban:avatar_hash:check";
        pub const BAN_AVATAR_HASH_REMOVE: &str = "ban:avatar_hash:remove";
        pub const BAN_PROFILE_SUBSTRING_ADD: &str = "ban:profile_substring:add";
        pub const BAN_PROFILE_SUBSTRING_CHECK: &str = "ban:profile_substring:check";
        pub const BAN_PROFILE_SUBSTRING_REMOVE: &str = "ban:profile_substring:remove";
        pub const BULK_ADD_GUILD_MEMBERS: &str = "bulk:add:guild_members";
        pub const BULK_DELETE_USERS: &str = "bulk:delete:users";
        pub const BULK_DELETE_USER_MESSAGES: &str = "bulk:delete:user_messages";
        pub const BULK_UPDATE_GUILD_FEATURES: &str = "bulk:update:guild_features";
        pub const BULK_UPDATE_USER_FLAGS: &str = "bulk:update:user_flags";
        pub const DISCOVERY_REMOVE: &str = "discovery:remove";
        pub const DISCOVERY_REVIEW: &str = "discovery:review";
        pub const ENFORCEMENT_ANNOTATE: &str = "enforcement:annotate";
        pub const ENFORCEMENT_VIEW: &str = "enforcement:view";
        pub const GATEWAY_MEMORY_STATS: &str = "gateway:memory_stats";
        pub const GATEWAY_RELOAD_ALL: &str = "gateway:reload_all";
        pub const GIFT_CODES_GENERATE: &str = "gift_codes:generate";
        pub const GUILD_AUDIT_LOG_VIEW: &str = "guild:audit_log:view";
        pub const GUILD_BAN_MEMBER: &str = "guild:ban_member";
        pub const GUILD_DELETE: &str = "guild:delete";
        pub const GUILD_FORCE_ADD_MEMBER: &str = "guild:force_add_member";
        pub const GUILD_KICK_MEMBER: &str = "guild:kick_member";
        pub const GUILD_LIST_MEMBERS: &str = "guild:list:members";
        pub const GUILD_LOOKUP: &str = "guild:lookup";
        pub const GUILD_RELOAD: &str = "guild:reload";
        pub const GUILD_SHUTDOWN: &str = "guild:shutdown";
        pub const GUILD_TRANSFER_OWNERSHIP: &str = "guild:transfer_ownership";
        pub const GUILD_UPDATE_BADGES: &str = "guild:update:badges";
        pub const GUILD_UPDATE_FEATURES: &str = "guild:update:features";
        pub const GUILD_UPDATE_NAME: &str = "guild:update:name";
        pub const GUILD_UPDATE_SETTINGS: &str = "guild:update:settings";
        pub const GUILD_UPDATE_VANITY: &str = "guild:update:vanity";
        pub const INSTANCE_CONFIG_UPDATE: &str = "instance:config:update";
        pub const INSTANCE_CONFIG_VIEW: &str = "instance:config:view";
        pub const INSTANCE_LIMIT_CONFIG_UPDATE: &str = "instance:limit_config:update";
        pub const INSTANCE_LIMIT_CONFIG_VIEW: &str = "instance:limit_config:view";
        pub const INVITE_DELETE: &str = "invite:delete";
        pub const MESSAGE_DELETE_ALL: &str = "message:delete_all";
        pub const MESSAGE_DELETE: &str = "message:delete";
        pub const MESSAGE_LOOKUP: &str = "message:lookup";
        pub const MESSAGE_SHRED: &str = "message:shred";
        pub const REGISTRATION_REVIEW: &str = "registration:review";
        pub const REPORT_DELETE: &str = "report:delete";
        pub const REPORT_RESOLVE: &str = "report:resolve";
        pub const REPORT_VIEW: &str = "report:view";
        pub const REPORT_VIEW_REPORTER_PII: &str = "report:view:reporter_pii";
        pub const SYSTEM_DM_SEND: &str = "system_dm:send";
        pub const USER_CANCEL_BULK_MESSAGE_DELETION: &str = "user:cancel:bulk_message_deletion";
        pub const USER_CREATE_PASSWORD_RESET_LINK: &str = "user:create:password_reset_link";
        pub const USER_DELETE_RECOVERY_KIT: &str = "user:delete:recovery_kit";
        pub const USER_DELETE: &str = "user:delete";
        pub const USER_LIST_DM_CHANNELS: &str = "user:list:dm_channels";
        pub const USER_LIST_GUILDS: &str = "user:list:guilds";
        pub const USER_LIST_RELATIONSHIPS: &str = "user:list:relationships";
        pub const USER_LIST_SESSIONS: &str = "user:list:sessions";
        pub const USER_LOOKUP: &str = "user:lookup";
        pub const USER_REMOVE_RELATIONSHIP: &str = "user:remove:relationship";
        pub const USER_VIEW_CONTACT_LOG: &str = "user:view:contact_log";
        pub const USER_VIEW_DOB: &str = "user:view:dob";
        pub const USER_VIEW_EMAIL: &str = "user:view:email";
        pub const USER_VIEW_IP: &str = "user:view:ip";
        pub const USER_TEMP_BAN: &str = "user:temp_ban";
        pub const USER_UPDATE_BADGES: &str = "user:update:badges";
        pub const USER_UPDATE_BOT_STATUS: &str = "user:update:bot_status";
        pub const USER_UPDATE_DOB: &str = "user:update:dob";
        pub const USER_UPDATE_EMAIL: &str = "user:update:email";
        pub const USER_UPDATE_FLAGS: &str = "user:update:flags";
        pub const USER_UPDATE_MFA: &str = "user:update:mfa";
        pub const USER_UPDATE_PROFILE: &str = "user:update:profile";
        pub const USER_UPDATE_TRAITS: &str = "user:update:traits";
        pub const USER_UPDATE_USERNAME: &str = "user:update:username";
        pub const VOICE_JOIN_TOKEN_CREATE: &str = "voice:join_token:create";
        pub const VOICE_JOIN_TOKEN_LIST: &str = "voice:join_token:list";
        pub const VOICE_JOIN_TOKEN_REVOKE: &str = "voice:join_token:revoke";
        pub const VOICE_REGION_CREATE: &str = "voice:region:create";
        pub const VOICE_REGION_DELETE: &str = "voice:region:delete";
        pub const VOICE_REGION_LIST: &str = "voice:region:list";
        pub const VOICE_REGION_UPDATE: &str = "voice:region:update";
        pub const VOICE_SERVER_CREATE: &str = "voice:server:create";
        pub const VOICE_SERVER_DELETE: &str = "voice:server:delete";
        pub const VOICE_SERVER_LIST: &str = "voice:server:list";
        pub const VOICE_SERVER_UPDATE: &str = "voice:server:update";
        pub const ENTRIES: &[(&str, &str)] = &[("WILDCARD", WILDCARD), ("ACL_SET_USER", ACL_SET_USER), ("ADMIN_API_KEY_MANAGE", ADMIN_API_KEY_MANAGE), ("APPLICATION_LOOKUP", APPLICATION_LOOKUP), ("APPLICATION_LIST_BY_OWNER", APPLICATION_LIST_BY_OWNER), ("APPLICATION_TRANSFER_OWNERSHIP", APPLICATION_TRANSFER_OWNERSHIP), ("ARCHIVE_TRIGGER_GUILD", ARCHIVE_TRIGGER_GUILD), ("ARCHIVE_TRIGGER_USER", ARCHIVE_TRIGGER_USER), ("ARCHIVE_VIEW_ALL", ARCHIVE_VIEW_ALL), ("ASSET_PURGE", ASSET_PURGE), ("AUDIT_LOG_VIEW", AUDIT_LOG_VIEW), ("AUTHENTICATE", AUTHENTICATE), ("JOBS_VIEW", JOBS_VIEW), ("JOBS_CANCEL", JOBS_CANCEL), ("BADGE_CREATE", BADGE_CREATE), ("BADGE_DELETE", BADGE_DELETE), ("BADGE_LIST", BADGE_LIST), ("BADGE_UPDATE", BADGE_UPDATE), ("BAN_EMAIL_ADD", BAN_EMAIL_ADD), ("BAN_EMAIL_CHECK", BAN_EMAIL_CHECK), ("BAN_EMAIL_REMOVE", BAN_EMAIL_REMOVE), ("BAN_PHRASE_ADD", BAN_PHRASE_ADD), ("BAN_PHRASE_CHECK", BAN_PHRASE_CHECK), ("BAN_PHRASE_REMOVE", BAN_PHRASE_REMOVE), ("BAN_IP_ADD", BAN_IP_ADD), ("BAN_IP_CHECK", BAN_IP_CHECK), ("BAN_IP_REMOVE", BAN_IP_REMOVE), ("BAN_URL_ADD", BAN_URL_ADD), ("BAN_URL_CHECK", BAN_URL_CHECK), ("BAN_URL_REMOVE", BAN_URL_REMOVE), ("BAN_URL_DOMAIN_ADD", BAN_URL_DOMAIN_ADD), ("BAN_URL_DOMAIN_CHECK", BAN_URL_DOMAIN_CHECK), ("BAN_URL_DOMAIN_REMOVE", BAN_URL_DOMAIN_REMOVE), ("BAN_FILE_SHA_ADD", BAN_FILE_SHA_ADD), ("BAN_FILE_SHA_CHECK", BAN_FILE_SHA_CHECK), ("BAN_FILE_SHA_REMOVE", BAN_FILE_SHA_REMOVE), ("BAN_AVATAR_HASH_ADD", BAN_AVATAR_HASH_ADD), ("BAN_AVATAR_HASH_CHECK", BAN_AVATAR_HASH_CHECK), ("BAN_AVATAR_HASH_REMOVE", BAN_AVATAR_HASH_REMOVE), ("BAN_PROFILE_SUBSTRING_ADD", BAN_PROFILE_SUBSTRING_ADD), ("BAN_PROFILE_SUBSTRING_CHECK", BAN_PROFILE_SUBSTRING_CHECK), ("BAN_PROFILE_SUBSTRING_REMOVE", BAN_PROFILE_SUBSTRING_REMOVE), ("BULK_ADD_GUILD_MEMBERS", BULK_ADD_GUILD_MEMBERS), ("BULK_DELETE_USERS", BULK_DELETE_USERS), ("BULK_DELETE_USER_MESSAGES", BULK_DELETE_USER_MESSAGES), ("BULK_UPDATE_GUILD_FEATURES", BULK_UPDATE_GUILD_FEATURES), ("BULK_UPDATE_USER_FLAGS", BULK_UPDATE_USER_FLAGS), ("DISCOVERY_REMOVE", DISCOVERY_REMOVE), ("DISCOVERY_REVIEW", DISCOVERY_REVIEW), ("ENFORCEMENT_ANNOTATE", ENFORCEMENT_ANNOTATE), ("ENFORCEMENT_VIEW", ENFORCEMENT_VIEW), ("GATEWAY_MEMORY_STATS", GATEWAY_MEMORY_STATS), ("GATEWAY_RELOAD_ALL", GATEWAY_RELOAD_ALL), ("GIFT_CODES_GENERATE", GIFT_CODES_GENERATE), ("GUILD_AUDIT_LOG_VIEW", GUILD_AUDIT_LOG_VIEW), ("GUILD_BAN_MEMBER", GUILD_BAN_MEMBER), ("GUILD_DELETE", GUILD_DELETE), ("GUILD_FORCE_ADD_MEMBER", GUILD_FORCE_ADD_MEMBER), ("GUILD_KICK_MEMBER", GUILD_KICK_MEMBER), ("GUILD_LIST_MEMBERS", GUILD_LIST_MEMBERS), ("GUILD_LOOKUP", GUILD_LOOKUP), ("GUILD_RELOAD", GUILD_RELOAD), ("GUILD_SHUTDOWN", GUILD_SHUTDOWN), ("GUILD_TRANSFER_OWNERSHIP", GUILD_TRANSFER_OWNERSHIP), ("GUILD_UPDATE_BADGES", GUILD_UPDATE_BADGES), ("GUILD_UPDATE_FEATURES", GUILD_UPDATE_FEATURES), ("GUILD_UPDATE_NAME", GUILD_UPDATE_NAME), ("GUILD_UPDATE_SETTINGS", GUILD_UPDATE_SETTINGS), ("GUILD_UPDATE_VANITY", GUILD_UPDATE_VANITY), ("INSTANCE_CONFIG_UPDATE", INSTANCE_CONFIG_UPDATE), ("INSTANCE_CONFIG_VIEW", INSTANCE_CONFIG_VIEW), ("INSTANCE_LIMIT_CONFIG_UPDATE", INSTANCE_LIMIT_CONFIG_UPDATE), ("INSTANCE_LIMIT_CONFIG_VIEW", INSTANCE_LIMIT_CONFIG_VIEW), ("INVITE_DELETE", INVITE_DELETE), ("MESSAGE_DELETE_ALL", MESSAGE_DELETE_ALL), ("MESSAGE_DELETE", MESSAGE_DELETE), ("MESSAGE_LOOKUP", MESSAGE_LOOKUP), ("MESSAGE_SHRED", MESSAGE_SHRED), ("REGISTRATION_REVIEW", REGISTRATION_REVIEW), ("REPORT_DELETE", REPORT_DELETE), ("REPORT_RESOLVE", REPORT_RESOLVE), ("REPORT_VIEW", REPORT_VIEW), ("REPORT_VIEW_REPORTER_PII", REPORT_VIEW_REPORTER_PII), ("SYSTEM_DM_SEND", SYSTEM_DM_SEND), ("USER_CANCEL_BULK_MESSAGE_DELETION", USER_CANCEL_BULK_MESSAGE_DELETION), ("USER_CREATE_PASSWORD_RESET_LINK", USER_CREATE_PASSWORD_RESET_LINK), ("USER_DELETE_RECOVERY_KIT", USER_DELETE_RECOVERY_KIT), ("USER_DELETE", USER_DELETE), ("USER_LIST_DM_CHANNELS", USER_LIST_DM_CHANNELS), ("USER_LIST_GUILDS", USER_LIST_GUILDS), ("USER_LIST_RELATIONSHIPS", USER_LIST_RELATIONSHIPS), ("USER_LIST_SESSIONS", USER_LIST_SESSIONS), ("USER_LOOKUP", USER_LOOKUP), ("USER_REMOVE_RELATIONSHIP", USER_REMOVE_RELATIONSHIP), ("USER_VIEW_CONTACT_LOG", USER_VIEW_CONTACT_LOG), ("USER_VIEW_DOB", USER_VIEW_DOB), ("USER_VIEW_EMAIL", USER_VIEW_EMAIL), ("USER_VIEW_IP", USER_VIEW_IP), ("USER_TEMP_BAN", USER_TEMP_BAN), ("USER_UPDATE_BADGES", USER_UPDATE_BADGES), ("USER_UPDATE_BOT_STATUS", USER_UPDATE_BOT_STATUS), ("USER_UPDATE_DOB", USER_UPDATE_DOB), ("USER_UPDATE_EMAIL", USER_UPDATE_EMAIL), ("USER_UPDATE_FLAGS", USER_UPDATE_FLAGS), ("USER_UPDATE_MFA", USER_UPDATE_MFA), ("USER_UPDATE_PROFILE", USER_UPDATE_PROFILE), ("USER_UPDATE_TRAITS", USER_UPDATE_TRAITS), ("USER_UPDATE_USERNAME", USER_UPDATE_USERNAME), ("VOICE_JOIN_TOKEN_CREATE", VOICE_JOIN_TOKEN_CREATE), ("VOICE_JOIN_TOKEN_LIST", VOICE_JOIN_TOKEN_LIST), ("VOICE_JOIN_TOKEN_REVOKE", VOICE_JOIN_TOKEN_REVOKE), ("VOICE_REGION_CREATE", VOICE_REGION_CREATE), ("VOICE_REGION_DELETE", VOICE_REGION_DELETE), ("VOICE_REGION_LIST", VOICE_REGION_LIST), ("VOICE_REGION_UPDATE", VOICE_REGION_UPDATE), ("VOICE_SERVER_CREATE", VOICE_SERVER_CREATE), ("VOICE_SERVER_DELETE", VOICE_SERVER_DELETE), ("VOICE_SERVER_LIST", VOICE_SERVER_LIST), ("VOICE_SERVER_UPDATE", VOICE_SERVER_UPDATE)];
    }
}

/// `packages/constants/src/AgeRangeConstants.ts`
pub mod age_range_constants {
    pub mod attested_age_floors {
        pub const ADULT: &str = "adult";
        pub const MINOR: &str = "minor";
        pub const UNDER_MINIMUM: &str = "under_minimum";
        pub const ENTRIES: &[(&str, &str)] = &[("ADULT", ADULT), ("MINOR", MINOR), ("UNDER_MINIMUM", UNDER_MINIMUM)];
    }
}

/// `packages/constants/src/AnnouncementConstants.ts`
pub mod announcement_constants {
    pub const CHANNEL_FOLLOWER_STATS_CACHE_SECONDS: u32 = 60;
    pub mod crosspost_channel_rate_limit {
        pub const MAX_ATTEMPTS: u32 = 10;
        pub const WINDOW_MS: u32 = 3600000;
        pub const ENTRIES: &[(&str, u32)] = &[("maxAttempts", MAX_ATTEMPTS), ("windowMs", WINDOW_MS)];
    }
    pub const CROSSPOST_CHUNK_RETRY_DELAYS_MS: &[u32] = &[10000, 30000, 60000, 120000, 300000, 600000, 1200000, 2400000];
    pub const CROSSPOST_FANOUT_CHUNK_SIZE: u32 = 25;
    pub const CROSSPOST_FANOUT_CONCURRENCY: u32 = 5;
    pub const CROSSPOST_FANOUT_PAGE_SIZE: u32 = 500;
    pub const CROSSPOST_PENDING_RECLAIM_AFTER_MS: u32 = 60000;
    pub const CROSSPOST_SOURCE_DELETED_CONTENT: &str = "[Original message deleted]";
    pub const CROSSPOST_SYNC_COALESCE_MS: u32 = 10000;
    pub const FOLLOWER_WEBHOOK_NAME_MAX_LENGTH: u32 = 80;
    pub mod published_message_edit_rate_limit {
        pub const MAX_ATTEMPTS: u32 = 3;
        pub const WINDOW_MS: u32 = 3600000;
        pub const ENTRIES: &[(&str, u32)] = &[("maxAttempts", MAX_ATTEMPTS), ("windowMs", WINDOW_MS)];
    }
}

/// `packages/constants/src/ApiErrorCodes.ts`
pub mod api_error_codes {
    pub mod api_error_codes {
        pub const ACCESS_DENIED: &str = "ACCESS_DENIED";
        pub const ANNOUNCEMENT_CHANNEL_REQUIRED: &str = "ANNOUNCEMENT_CHANNEL_REQUIRED";
        pub const BAD_GATEWAY: &str = "BAD_GATEWAY";
        pub const BAD_REQUEST: &str = "BAD_REQUEST";
        pub const BLUESKY_OAUTH_AUTHORIZATION_FAILED: &str = "BLUESKY_OAUTH_AUTHORIZATION_FAILED";
        pub const BLUESKY_OAUTH_NOT_ENABLED: &str = "BLUESKY_OAUTH_NOT_ENABLED";
        pub const ACCOUNT_LIMITED: &str = "ACCOUNT_LIMITED";
        pub const ACCOUNT_IDENTITY_LOCKED: &str = "ACCOUNT_IDENTITY_LOCKED";
        pub const ACCOUNT_SUSPENDED_PERMANENTLY: &str = "ACCOUNT_SUSPENDED_PERMANENTLY";
        pub const ACCOUNT_SUSPENDED_TEMPORARILY: &str = "ACCOUNT_SUSPENDED_TEMPORARILY";
        pub const ACCOUNT_TOO_NEW_FOR_GUILD: &str = "ACCOUNT_TOO_NEW_FOR_GUILD";
        pub const ACLS_MUST_BE_NON_EMPTY: &str = "ACLS_MUST_BE_NON_EMPTY";
        pub const ADMIN_API_KEY_NOT_FOUND: &str = "ADMIN_API_KEY_NOT_FOUND";
        pub const ALREADY_FRIENDS: &str = "ALREADY_FRIENDS";
        pub const PLAY_INTEGRITY_APP_NOT_RECOGNIZED: &str = "PLAY_INTEGRITY_APP_NOT_RECOGNIZED";
        pub const BOTS_CANNOT_CREATE_GUILDS: &str = "BOTS_CANNOT_CREATE_GUILDS";
        pub const BOTS_CANNOT_SEND_FRIEND_REQUESTS: &str = "BOTS_CANNOT_SEND_FRIEND_REQUESTS";
        pub const BOTS_CANNOT_VOTE: &str = "BOTS_CANNOT_VOTE";
        pub const BOT_ALREADY_IN_GUILD: &str = "BOT_ALREADY_IN_GUILD";
        pub const BOT_IS_PRIVATE: &str = "BOT_IS_PRIVATE";
        pub const BOT_USER_AUTH_ENDPOINT_ACCESS_DENIED: &str = "BOT_USER_AUTH_ENDPOINT_ACCESS_DENIED";
        pub const BOT_USER_AUTH_SESSION_CREATION_DENIED: &str = "BOT_USER_AUTH_SESSION_CREATION_DENIED";
        pub const BOT_USER_GENERATION_FAILED: &str = "BOT_USER_GENERATION_FAILED";
        pub const BOT_USER_NOT_FOUND: &str = "BOT_USER_NOT_FOUND";
        pub const CALL_ALREADY_EXISTS: &str = "CALL_ALREADY_EXISTS";
        pub const CANNOT_EDIT_OTHER_USER_MESSAGE: &str = "CANNOT_EDIT_OTHER_USER_MESSAGE";
        pub const CANNOT_EDIT_POLL_MESSAGE: &str = "CANNOT_EDIT_POLL_MESSAGE";
        pub const CANNOT_END_OTHER_USERS_POLL: &str = "CANNOT_END_OTHER_USERS_POLL";
        pub const CANNOT_EXECUTE_ON_DM: &str = "CANNOT_EXECUTE_ON_DM";
        pub const CANNOT_BLOCK_SYSTEM_USER: &str = "CANNOT_BLOCK_SYSTEM_USER";
        pub const CANNOT_FORWARD_POLL: &str = "CANNOT_FORWARD_POLL";
        pub const CANNOT_MODIFY_SYSTEM_WEBHOOK: &str = "CANNOT_MODIFY_SYSTEM_WEBHOOK";
        pub const CANNOT_REDEEM_PLUTONIUM_WITH_VISIONARY: &str = "CANNOT_REDEEM_PLUTONIUM_WITH_VISIONARY";
        pub const CANNOT_REPORT_GUILD: &str = "CANNOT_REPORT_GUILD";
        pub const CANNOT_REPORT_OWN_GUILD: &str = "CANNOT_REPORT_OWN_GUILD";
        pub const CANNOT_REPORT_OWN_MESSAGE: &str = "CANNOT_REPORT_OWN_MESSAGE";
        pub const CANNOT_REPORT_YOURSELF: &str = "CANNOT_REPORT_YOURSELF";
        pub const CANNOT_SELECT_MULTIPLE_ANSWERS: &str = "CANNOT_SELECT_MULTIPLE_ANSWERS";
        pub const CANNOT_SEND_EMPTY_MESSAGE: &str = "CANNOT_SEND_EMPTY_MESSAGE";
        pub const CANNOT_SEND_FRIEND_REQUEST_TO_BLOCKED_USER: &str = "CANNOT_SEND_FRIEND_REQUEST_TO_BLOCKED_USER";
        pub const CANNOT_SEND_FRIEND_REQUEST_TO_SELF: &str = "CANNOT_SEND_FRIEND_REQUEST_TO_SELF";
        pub const CANNOT_SEND_MESSAGES_IN_NON_TEXT_CHANNEL: &str = "CANNOT_SEND_MESSAGES_IN_NON_TEXT_CHANNEL";
        pub const CANNOT_SEND_MESSAGES_TO_USER: &str = "CANNOT_SEND_MESSAGES_TO_USER";
        pub const CANNOT_SEND_POLL_IN_CHANNEL: &str = "CANNOT_SEND_POLL_IN_CHANNEL";
        pub const CANNOT_SEND_POLL_IN_PERSONAL_NOTES: &str = "CANNOT_SEND_POLL_IN_PERSONAL_NOTES";
        pub const CANNOT_TRANSFER_OWNERSHIP_TO_BOT: &str = "CANNOT_TRANSFER_OWNERSHIP_TO_BOT";
        pub const CAPTCHA_REQUIRED: &str = "CAPTCHA_REQUIRED";
        pub const CHANNEL_ALREADY_FOLLOWED: &str = "CHANNEL_ALREADY_FOLLOWED";
        pub const CHANNEL_HAS_FOLLOWED_CHANNELS: &str = "CHANNEL_HAS_FOLLOWED_CHANNELS";
        pub const CHANNEL_HAS_THREADS: &str = "CHANNEL_HAS_THREADS";
        pub const CHANNEL_TYPE_CONVERSION_NOT_SUPPORTED: &str = "CHANNEL_TYPE_CONVERSION_NOT_SUPPORTED";
        pub const CLIENT_UPDATE_REQUIRED: &str = "CLIENT_UPDATE_REQUIRED";
        pub const COMMUNICATION_DISABLED: &str = "COMMUNICATION_DISABLED";
        pub const COMMUNITY_MEMBER_DMS_DISABLED: &str = "COMMUNITY_MEMBER_DMS_DISABLED";
        pub const CONNECTION_ALREADY_EXISTS: &str = "CONNECTION_ALREADY_EXISTS";
        pub const CONNECTION_INITIATION_TOKEN_INVALID: &str = "CONNECTION_INITIATION_TOKEN_INVALID";
        pub const CONNECTION_INVALID_TYPE: &str = "CONNECTION_INVALID_TYPE";
        pub const CONNECTION_LIMIT_REACHED: &str = "CONNECTION_LIMIT_REACHED";
        pub const CONNECTION_NOT_FOUND: &str = "CONNECTION_NOT_FOUND";
        pub const CONNECTION_VERIFICATION_FAILED: &str = "CONNECTION_VERIFICATION_FAILED";
        pub const CONFLICT: &str = "CONFLICT";
        pub const CONTENT_BLOCKED: &str = "CONTENT_BLOCKED";
        pub const DELETION_FAILED: &str = "DELETION_FAILED";
        pub const DISCOVERY_ALREADY_APPLIED: &str = "DISCOVERY_ALREADY_APPLIED";
        pub const DISCOVERY_APPLICATION_ALREADY_REVIEWED: &str = "DISCOVERY_APPLICATION_ALREADY_REVIEWED";
        pub const DISCOVERY_APPLICATION_NOT_FOUND: &str = "DISCOVERY_APPLICATION_NOT_FOUND";
        pub const DISCOVERY_DISABLED: &str = "DISCOVERY_DISABLED";
        pub const DISCOVERY_INSUFFICIENT_MEMBERS: &str = "DISCOVERY_INSUFFICIENT_MEMBERS";
        pub const DISCOVERY_NOT_DISCOVERABLE: &str = "DISCOVERY_NOT_DISCOVERABLE";
        pub const DISCRIMINATOR_REQUIRED: &str = "DISCRIMINATOR_REQUIRED";
        pub const EMAIL_DELIVERY_OFF: &str = "EMAIL_DELIVERY_OFF";
        pub const EMAIL_SERVICE_NOT_TESTABLE: &str = "EMAIL_SERVICE_NOT_TESTABLE";
        pub const EMAIL_UNAVAILABLE_ON_INSTANCE: &str = "EMAIL_UNAVAILABLE_ON_INSTANCE";
        pub const EMAIL_VERIFICATION_REQUIRED: &str = "EMAIL_VERIFICATION_REQUIRED";
        pub const DIRECT_MESSAGE_EMAIL_VERIFICATION_REQUIRED: &str = "DIRECT_MESSAGE_EMAIL_VERIFICATION_REQUIRED";
        pub const ENFORCEMENT_ACCOUNT_CLOSED: &str = "ENFORCEMENT_ACCOUNT_CLOSED";
        pub const ENFORCEMENT_DECISION_ENDED: &str = "ENFORCEMENT_DECISION_ENDED";
        pub const ENFORCEMENT_DECISION_OWNS_STATE: &str = "ENFORCEMENT_DECISION_OWNS_STATE";
        pub const ENFORCEMENT_DECISION_REPLACED: &str = "ENFORCEMENT_DECISION_REPLACED";
        pub const ENFORCEMENT_DELETION_STARTED: &str = "ENFORCEMENT_DELETION_STARTED";
        pub const FOLLOW_TARGET_CONTENT_WARNING_REQUIRED: &str = "FOLLOW_TARGET_CONTENT_WARNING_REQUIRED";
        pub const FOLLOW_TARGET_NOT_AGE_RESTRICTED: &str = "FOLLOW_TARGET_NOT_AGE_RESTRICTED";
        pub const FRIEND_REQUEST_EMAIL_VERIFICATION_REQUIRED: &str = "FRIEND_REQUEST_EMAIL_VERIFICATION_REQUIRED";
        pub const GUILD_CREATION_EMAIL_VERIFICATION_REQUIRED: &str = "GUILD_CREATION_EMAIL_VERIFICATION_REQUIRED";
        pub const GUILD_CREATION_PERMISSION_REQUIRED: &str = "GUILD_CREATION_PERMISSION_REQUIRED";
        pub const GUILD_EMAIL_VERIFICATION_REQUIRED: &str = "GUILD_EMAIL_VERIFICATION_REQUIRED";
        pub const INVALID_FOLLOW_TARGET_CHANNEL: &str = "INVALID_FOLLOW_TARGET_CHANNEL";
        pub const MESSAGE_ALREADY_CROSSPOSTED: &str = "MESSAGE_ALREADY_CROSSPOSTED";
        pub const MESSAGE_CROSSPOST_RATE_LIMITED: &str = "MESSAGE_CROSSPOST_RATE_LIMITED";
        pub const MESSAGE_NOT_CROSSPOSTABLE: &str = "MESSAGE_NOT_CROSSPOSTABLE";
        pub const MFA_EMAIL_VERIFICATION_REQUIRED: &str = "MFA_EMAIL_VERIFICATION_REQUIRED";
        pub const PROFILE_EMAIL_VERIFICATION_REQUIRED: &str = "PROFILE_EMAIL_VERIFICATION_REQUIRED";
        pub const PUBLISHED_MESSAGE_EDIT_RATE_LIMITED: &str = "PUBLISHED_MESSAGE_EDIT_RATE_LIMITED";
        pub const PURCHASE_EMAIL_VERIFICATION_REQUIRED: &str = "PURCHASE_EMAIL_VERIFICATION_REQUIRED";
        pub const POLL_VOTE_EMAIL_VERIFICATION_REQUIRED: &str = "POLL_VOTE_EMAIL_VERIFICATION_REQUIRED";
        pub const REACTION_EMAIL_VERIFICATION_REQUIRED: &str = "REACTION_EMAIL_VERIFICATION_REQUIRED";
        pub const REPORT_EMAIL_VERIFICATION_REQUIRED: &str = "REPORT_EMAIL_VERIFICATION_REQUIRED";
        pub const REGISTRATION_CLOSED: &str = "REGISTRATION_CLOSED";
        pub const REGISTRATION_CREDENTIAL_REQUIRED: &str = "REGISTRATION_CREDENTIAL_REQUIRED";
        pub const REGISTRATION_CREDENTIALS_REQUIRED: &str = "REGISTRATION_CREDENTIALS_REQUIRED";
        pub const REGISTRATION_PENDING_APPROVAL: &str = "REGISTRATION_PENDING_APPROVAL";
        pub const REGISTRATION_REJECTED: &str = "REGISTRATION_REJECTED";
        pub const REGISTRATION_URL_INVALID: &str = "REGISTRATION_URL_INVALID";
        pub const EXPLICIT_CONTENT_CANNOT_BE_SENT: &str = "EXPLICIT_CONTENT_CANNOT_BE_SENT";
        pub const FEATURE_NOT_AVAILABLE_SELF_HOSTED: &str = "FEATURE_NOT_AVAILABLE_SELF_HOSTED";
        pub const FEATURE_TEMPORARILY_DISABLED: &str = "FEATURE_TEMPORARILY_DISABLED";
        pub const FILE_SIZE_TOO_LARGE: &str = "FILE_SIZE_TOO_LARGE";
        pub const FORBIDDEN: &str = "FORBIDDEN";
        pub const FORUM_TAG_NAMES_MUST_BE_UNIQUE: &str = "FORUM_TAG_NAMES_MUST_BE_UNIQUE";
        pub const FORUM_TAG_REQUIRED: &str = "FORUM_TAG_REQUIRED";
        pub const FRIEND_REQUEST_BLOCKED: &str = "FRIEND_REQUEST_BLOCKED";
        pub const GATEWAY_TIMEOUT: &str = "GATEWAY_TIMEOUT";
        pub const GENERAL_ERROR: &str = "GENERAL_ERROR";
        pub const GONE: &str = "GONE";
        pub const GIFT_CODE_ALREADY_REDEEMED: &str = "GIFT_CODE_ALREADY_REDEEMED";
        pub const GIFT_CODE_COMMUNITY_MEMBERS_ONLY: &str = "GIFT_CODE_COMMUNITY_MEMBERS_ONLY";
        pub const GIFT_CODE_NON_PREMIUM_ONLY: &str = "GIFT_CODE_NON_PREMIUM_ONLY";
        pub const GIFT_CODE_RECIPIENT_ONLY: &str = "GIFT_CODE_RECIPIENT_ONLY";
        pub const GIFT_LINK_EXPIRED: &str = "GIFT_LINK_EXPIRED";
        pub const GUILD_TEMPLATE_INVALID: &str = "GUILD_TEMPLATE_INVALID";
        pub const GUILD_VERIFICATION_REQUIRED: &str = "GUILD_VERIFICATION_REQUIRED";
        pub const HANDOFF_ATTEMPTS_EXCEEDED: &str = "HANDOFF_ATTEMPTS_EXCEEDED";
        pub const HANDOFF_CODE_ALREADY_USED: &str = "HANDOFF_CODE_ALREADY_USED";
        pub const HANDOFF_CODE_EXPIRED: &str = "HANDOFF_CODE_EXPIRED";
        pub const HARVEST_EXPIRED: &str = "HARVEST_EXPIRED";
        pub const HARVEST_FAILED: &str = "HARVEST_FAILED";
        pub const HARVEST_NOT_READY: &str = "HARVEST_NOT_READY";
        pub const HIDE_MEDIA_DOWNLOAD_OPTION_MEDIA_ONLY: &str = "HIDE_MEDIA_DOWNLOAD_OPTION_MEDIA_ONLY";
        pub const INTERNAL_SERVER_ERROR: &str = "INTERNAL_SERVER_ERROR";
        pub const INVALID_ACLS_FORMAT: &str = "INVALID_ACLS_FORMAT";
        pub const INVALID_API_ORIGIN: &str = "INVALID_API_ORIGIN";
        pub const INVALID_AUTH_TOKEN: &str = "INVALID_AUTH_TOKEN";
        pub const INVALID_BOT_FLAG: &str = "INVALID_BOT_FLAG";
        pub const INVALID_CAPTCHA: &str = "INVALID_CAPTCHA";
        pub const INVALID_CHANNEL_TYPE_FOR_CALL: &str = "INVALID_CHANNEL_TYPE_FOR_CALL";
        pub const INVALID_CHANNEL_TYPE: &str = "INVALID_CHANNEL_TYPE";
        pub const INVALID_DSA_REPORT_TARGET: &str = "INVALID_DSA_REPORT_TARGET";
        pub const INVALID_DSA_TICKET: &str = "INVALID_DSA_TICKET";
        pub const INVALID_DSA_VERIFICATION_CODE: &str = "INVALID_DSA_VERIFICATION_CODE";
        pub const INVALID_FLAGS_FORMAT: &str = "INVALID_FLAGS_FORMAT";
        pub const INVALID_FORM_BODY: &str = "INVALID_FORM_BODY";
        pub const INVALID_HANDOFF_CODE: &str = "INVALID_HANDOFF_CODE";
        pub const INVALID_ORIGIN_HANDOFF_NONCE: &str = "INVALID_ORIGIN_HANDOFF_NONCE";
        pub const INVALID_PASSKEY_BRIDGE_NONCE: &str = "INVALID_PASSKEY_BRIDGE_NONCE";
        pub const INVALID_PERMISSIONS_INTEGER: &str = "INVALID_PERMISSIONS_INTEGER";
        pub const INVALID_PERMISSIONS_NEGATIVE: &str = "INVALID_PERMISSIONS_NEGATIVE";
        pub const INVALID_REPORT_FLOW_ANSWERS: &str = "INVALID_REPORT_FLOW_ANSWERS";
        pub const INVALID_REQUEST: &str = "INVALID_REQUEST";
        pub const INVALID_STREAM_KEY_FORMAT: &str = "INVALID_STREAM_KEY_FORMAT";
        pub const INVALID_STREAM_THUMBNAIL_PAYLOAD: &str = "INVALID_STREAM_THUMBNAIL_PAYLOAD";
        pub const INVALID_SYSTEM_FLAG: &str = "INVALID_SYSTEM_FLAG";
        pub const INVALID_TIMESTAMP: &str = "INVALID_TIMESTAMP";
        pub const INVALID_TOKEN: &str = "INVALID_TOKEN";
        pub const INVALID_THREAD_NOTIFICATION_SETTINGS: &str = "INVALID_THREAD_NOTIFICATION_SETTINGS";
        pub const INVALID_WEBAUTHN_AUTHENTICATION_COUNTER: &str = "INVALID_WEBAUTHN_AUTHENTICATION_COUNTER";
        pub const INVALID_WEBAUTHN_CREDENTIAL_COUNTER: &str = "INVALID_WEBAUTHN_CREDENTIAL_COUNTER";
        pub const INVALID_WEBAUTHN_CREDENTIAL: &str = "INVALID_WEBAUTHN_CREDENTIAL";
        pub const INVALID_WEBAUTHN_PUBLIC_KEY_FORMAT: &str = "INVALID_WEBAUTHN_PUBLIC_KEY_FORMAT";
        pub const INVITES_DISABLED: &str = "INVITES_DISABLED";
        pub const IP_AUTHORIZATION_REQUIRED: &str = "IP_AUTHORIZATION_REQUIRED";
        pub const IP_AUTHORIZATION_RESEND_COOLDOWN: &str = "IP_AUTHORIZATION_RESEND_COOLDOWN";
        pub const IP_AUTHORIZATION_RESEND_LIMIT_EXCEEDED: &str = "IP_AUTHORIZATION_RESEND_LIMIT_EXCEEDED";
        pub const GLOBAL_IP_BANNED: &str = "GLOBAL_IP_BANNED";
        pub const GLOBAL_IP_TEMPORARILY_BANNED: &str = "GLOBAL_IP_TEMPORARILY_BANNED";
        pub const GLOBAL_NETWORK_NOT_ALLOWED: &str = "GLOBAL_NETWORK_NOT_ALLOWED";
        pub const IP_BAN_DECLINED: &str = "IP_BAN_DECLINED";
        pub const IP_BAN_LINKED_TO_DECISION: &str = "IP_BAN_LINKED_TO_DECISION";
        pub const MAX_APPLICATIONS: &str = "MAX_APPLICATIONS";
        pub const MAX_BADGES: &str = "MAX_BADGES";
        pub const MAX_BOOKMARKS: &str = "MAX_BOOKMARKS";
        pub const MAX_ACTIVE_THREADS: &str = "MAX_ACTIVE_THREADS";
        pub const MAX_CATEGORY_CHANNELS: &str = "MAX_CATEGORY_CHANNELS";
        pub const MAX_EMOJIS: &str = "MAX_EMOJIS";
        pub const MAX_FAVORITE_MEMES: &str = "MAX_FAVORITE_MEMES";
        pub const MAX_FRIENDS: &str = "MAX_FRIENDS";
        pub const MAX_FORUM_TAGS: &str = "MAX_FORUM_TAGS";
        pub const MAX_GROUP_DM_RECIPIENTS: &str = "MAX_GROUP_DM_RECIPIENTS";
        pub const MAX_GROUP_DMS: &str = "MAX_GROUP_DMS";
        pub const GROUP_DM_RECIPIENTS_NOT_ADDABLE: &str = "GROUP_DM_RECIPIENTS_NOT_ADDABLE";
        pub const GROUP_DM_MATURE_CONTENT_INELIGIBLE: &str = "GROUP_DM_MATURE_CONTENT_INELIGIBLE";
        pub const MAX_GUILD_CHANNELS: &str = "MAX_GUILD_CHANNELS";
        pub const MAX_GUILD_MEMBERS: &str = "MAX_GUILD_MEMBERS";
        pub const MAX_GUILD_ROLES: &str = "MAX_GUILD_ROLES";
        pub const MAX_GUILDS: &str = "MAX_GUILDS";
        pub const MAX_PINNED_THREADS_IN_FORUM: &str = "MAX_PINNED_THREADS_IN_FORUM";
        pub const MAX_INVITES: &str = "MAX_INVITES";
        pub const MAX_POLL_VOTES: &str = "MAX_POLL_VOTES";
        pub const MAX_REACTIONS: &str = "MAX_REACTIONS";
        pub const MAX_SELF_ASSIGNED_ROLES: &str = "MAX_SELF_ASSIGNED_ROLES";
        pub const MAX_STICKERS: &str = "MAX_STICKERS";
        pub const MAX_THREAD_MEMBERS: &str = "MAX_THREAD_MEMBERS";
        pub const MAX_WEBHOOKS_PER_CHANNEL: &str = "MAX_WEBHOOKS_PER_CHANNEL";
        pub const MAX_WEBHOOKS_PER_GUILD: &str = "MAX_WEBHOOKS_PER_GUILD";
        pub const MEDIA_METADATA_ERROR: &str = "MEDIA_METADATA_ERROR";
        pub const METHOD_NOT_ALLOWED: &str = "METHOD_NOT_ALLOWED";
        pub const MISSING_ACCESS: &str = "MISSING_ACCESS";
        pub const MISSING_ACL: &str = "MISSING_ACL";
        pub const MISSING_AUTHORIZATION: &str = "MISSING_AUTHORIZATION";
        pub const MISSING_OAUTH_SCOPE: &str = "MISSING_OAUTH_SCOPE";
        pub const MISSING_PERMISSIONS: &str = "MISSING_PERMISSIONS";
        pub const NO_ACTIVE_CALL: &str = "NO_ACTIVE_CALL";
        pub const NO_ACTIVE_SUBSCRIPTION: &str = "NO_ACTIVE_SUBSCRIPTION";
        pub const NO_TAGS_AVAILABLE_TO_NON_MODERATORS: &str = "NO_TAGS_AVAILABLE_TO_NON_MODERATORS";
        pub const NOT_FOUND: &str = "NOT_FOUND";
        pub const NOT_IMPLEMENTED: &str = "NOT_IMPLEMENTED";
        pub const NO_PASSKEYS_REGISTERED: &str = "NO_PASSKEYS_REGISTERED";
        pub const NO_PENDING_DELETION: &str = "NO_PENDING_DELETION";
        pub const NO_USERS_WITH_FLUXERTAG_EXIST: &str = "NO_USERS_WITH_FLUXERTAG_EXIST";
        pub const NOT_A_BOT_APPLICATION: &str = "NOT_A_BOT_APPLICATION";
        pub const NOT_A_POLL_MESSAGE: &str = "NOT_A_POLL_MESSAGE";
        pub const NOT_FRIENDS_WITH_USER: &str = "NOT_FRIENDS_WITH_USER";
        pub const NSFW_CONTENT_AGE_RESTRICTED: &str = "NSFW_CONTENT_AGE_RESTRICTED";
        pub const PASSKEY_AUTHENTICATION_FAILED: &str = "PASSKEY_AUTHENTICATION_FAILED";
        pub const PASSKEY_CONFIRMATION_REQUIRED: &str = "PASSKEY_CONFIRMATION_REQUIRED";
        pub const POLL_EXPIRED: &str = "POLL_EXPIRED";
        pub const POLLS_UNAVAILABLE: &str = "POLLS_UNAVAILABLE";
        pub const PREMIUM_PURCHASE_BLOCKED: &str = "PREMIUM_PURCHASE_BLOCKED";
        pub const PREVIEW_MUST_BE_JPEG: &str = "PREVIEW_MUST_BE_JPEG";
        pub const PROCESSING_FAILED: &str = "PROCESSING_FAILED";
        pub const RATE_LIMITED: &str = "RATE_LIMITED";
        pub const REPORT_ALREADY_RESOLVED: &str = "REPORT_ALREADY_RESOLVED";
        pub const REPORT_BANNED: &str = "REPORT_BANNED";
        pub const REPORT_FLOW_OUTDATED: &str = "REPORT_FLOW_OUTDATED";
        pub const REPORT_UNDER_LEGAL_HOLD: &str = "REPORT_UNDER_LEGAL_HOLD";
        pub const RESPONSE_VALIDATION_ERROR: &str = "RESPONSE_VALIDATION_ERROR";
        pub const RESOURCE_LOCKED: &str = "RESOURCE_LOCKED";
        pub const SERVICE_UNAVAILABLE: &str = "SERVICE_UNAVAILABLE";
        pub const SESSION_TOKEN_MISMATCH: &str = "SESSION_TOKEN_MISMATCH";
        pub const SINGLE_COMMUNITY_CANNOT_CREATE_GUILDS: &str = "SINGLE_COMMUNITY_CANNOT_CREATE_GUILDS";
        pub const SINGLE_COMMUNITY_CANNOT_DELETE: &str = "SINGLE_COMMUNITY_CANNOT_DELETE";
        pub const SINGLE_COMMUNITY_CANNOT_LEAVE: &str = "SINGLE_COMMUNITY_CANNOT_LEAVE";
        pub const INSTANCE_POLICY_TRANSITION_NOT_ALLOWED: &str = "INSTANCE_POLICY_TRANSITION_NOT_ALLOWED";
        pub const SLOWMODE_RATE_LIMITED: &str = "SLOWMODE_RATE_LIMITED";
        pub const SEARCH_INDEX_NOT_READY: &str = "SEARCH_INDEX_NOT_READY";
        pub const SSO_PROVIDER_UNAVAILABLE: &str = "SSO_PROVIDER_UNAVAILABLE";
        pub const SSO_REQUIRED: &str = "SSO_REQUIRED";
        pub const LOCAL_SIGN_IN_METHOD_REQUIRED: &str = "LOCAL_SIGN_IN_METHOD_REQUIRED";
        pub const STREAM_KEY_CHANNEL_MISMATCH: &str = "STREAM_KEY_CHANNEL_MISMATCH";
        pub const STREAM_KEY_SCOPE_MISMATCH: &str = "STREAM_KEY_SCOPE_MISMATCH";
        pub const STRIPE_BILLING_CYCLE_CHANGE_NEEDS_RESUBSCRIBE: &str = "STRIPE_BILLING_CYCLE_CHANGE_NEEDS_RESUBSCRIBE";
        pub const STRIPE_ERROR: &str = "STRIPE_ERROR";
        pub const STRIPE_GIFT_REDEMPTION_IN_PROGRESS: &str = "STRIPE_GIFT_REDEMPTION_IN_PROGRESS";
        pub const STRIPE_INVALID_PRODUCT: &str = "STRIPE_INVALID_PRODUCT";
        pub const STRIPE_INVALID_PRODUCT_CONFIGURATION: &str = "STRIPE_INVALID_PRODUCT_CONFIGURATION";
        pub const STRIPE_NO_ACTIVE_SUBSCRIPTION: &str = "STRIPE_NO_ACTIVE_SUBSCRIPTION";
        pub const STRIPE_NO_PURCHASE_HISTORY: &str = "STRIPE_NO_PURCHASE_HISTORY";
        pub const STRIPE_REFUND_OUTSIDE_WINDOW: &str = "STRIPE_REFUND_OUTSIDE_WINDOW";
        pub const STRIPE_REFUND_COOLDOWN_ACTIVE: &str = "STRIPE_REFUND_COOLDOWN_ACTIVE";
        pub const STRIPE_NO_SUBSCRIPTION: &str = "STRIPE_NO_SUBSCRIPTION";
        pub const STRIPE_PAYMENT_NOT_AVAILABLE: &str = "STRIPE_PAYMENT_NOT_AVAILABLE";
        pub const STRIPE_SUBSCRIPTION_ALREADY_CANCELING: &str = "STRIPE_SUBSCRIPTION_ALREADY_CANCELING";
        pub const STRIPE_SUBSCRIPTION_NOT_CANCELING: &str = "STRIPE_SUBSCRIPTION_NOT_CANCELING";
        pub const STRIPE_WEBHOOK_NOT_AVAILABLE: &str = "STRIPE_WEBHOOK_NOT_AVAILABLE";
        pub const STRIPE_WEBHOOK_SIGNATURE_INVALID: &str = "STRIPE_WEBHOOK_SIGNATURE_INVALID";
        pub const STRIPE_WEBHOOK_SIGNATURE_MISSING: &str = "STRIPE_WEBHOOK_SIGNATURE_MISSING";
        pub const DIRECT_MESSAGES_DISABLED: &str = "DIRECT_MESSAGES_DISABLED";
        pub const FRIENDS_DISABLED: &str = "FRIENDS_DISABLED";
        pub const PERSONAL_NOTES_DISABLED: &str = "PERSONAL_NOTES_DISABLED";
        pub const NEW_CONVERSATIONS_LIMITED: &str = "NEW_CONVERSATIONS_LIMITED";
        pub const OPERATOR_PASS_DELIVERY_CONSENT_REQUIRED: &str = "OPERATOR_PASS_DELIVERY_CONSENT_REQUIRED";
        pub const OPERATOR_PASS_CERTIFICATE_NAME_REJECTED: &str = "OPERATOR_PASS_CERTIFICATE_NAME_REJECTED";
        pub const OPERATOR_PASS_AGE_CONFIRMATION_REQUIRED: &str = "OPERATOR_PASS_AGE_CONFIRMATION_REQUIRED";
        pub const OPERATOR_PASS_OFFER_UNAVAILABLE: &str = "OPERATOR_PASS_OFFER_UNAVAILABLE";
        pub const OPERATOR_PASS_OFFER_BUSY: &str = "OPERATOR_PASS_OFFER_BUSY";
        pub const OPERATOR_PASS_RECIPIENT_NOT_FRIEND: &str = "OPERATOR_PASS_RECIPIENT_NOT_FRIEND";
        pub const OPERATOR_PASS_NOT_TRANSFERABLE: &str = "OPERATOR_PASS_NOT_TRANSFERABLE";
        pub const OPERATOR_PASS_LAST_PASS_CONFIRMATION_REQUIRED: &str = "OPERATOR_PASS_LAST_PASS_CONFIRMATION_REQUIRED";
        pub const UNKNOWN_OPERATOR_PASS_OFFER: &str = "UNKNOWN_OPERATOR_PASS_OFFER";
        pub const UNKNOWN_OPERATOR_PASS_UNIT: &str = "UNKNOWN_OPERATOR_PASS_UNIT";
        pub const OPERATOR_PASS_WALL_NAME_REQUIRED: &str = "OPERATOR_PASS_WALL_NAME_REQUIRED";
        pub const OPERATOR_PASS_WALL_NAME_REJECTED: &str = "OPERATOR_PASS_WALL_NAME_REJECTED";
        pub const OPERATOR_PASS_WALL_QUOTE_INVALID: &str = "OPERATOR_PASS_WALL_QUOTE_INVALID";
        pub const OPERATOR_PASS_WALL_QUOTE_REJECTED: &str = "OPERATOR_PASS_WALL_QUOTE_REJECTED";
        pub const OPERATOR_PASS_NOT_HELD: &str = "OPERATOR_PASS_NOT_HELD";
        pub const UNKNOWN_OPERATOR_PASS_WALL_ENTRY: &str = "UNKNOWN_OPERATOR_PASS_WALL_ENTRY";
        pub const OPERATOR_PASS_RELEASE_ALREADY_PUBLISHED: &str = "OPERATOR_PASS_RELEASE_ALREADY_PUBLISHED";
        pub const OPERATOR_PASS_RELEASE_NOT_READY: &str = "OPERATOR_PASS_RELEASE_NOT_READY";
        pub const UNKNOWN_OPERATOR_PASS_RELEASE_ENTRY: &str = "UNKNOWN_OPERATOR_PASS_RELEASE_ENTRY";
        pub const OPERATOR_PASS_PRICE_CHANGED: &str = "OPERATOR_PASS_PRICE_CHANGED";
        pub const OPERATOR_PASS_REMOVAL_LIMITED_FIRST: &str = "OPERATOR_PASS_REMOVAL_LIMITED_FIRST";
        pub const OPERATOR_PASS_REMOVAL_NOTICE_REQUIRED: &str = "OPERATOR_PASS_REMOVAL_NOTICE_REQUIRED";
        pub const OPERATOR_PASS_EMAIL_UNDELIVERABLE: &str = "OPERATOR_PASS_EMAIL_UNDELIVERABLE";
        pub const OPERATOR_PASS_REMOVED: &str = "OPERATOR_PASS_REMOVED";
        pub const OPERATOR_PASS_TERMS_NOT_ACCEPTED: &str = "OPERATOR_PASS_TERMS_NOT_ACCEPTED";
        pub const OPERATOR_PASS_VISIONARY_UNAVAILABLE: &str = "OPERATOR_PASS_VISIONARY_UNAVAILABLE";
        pub const OPERATOR_PASS_WITHDRAWAL_UNAVAILABLE: &str = "OPERATOR_PASS_WITHDRAWAL_UNAVAILABLE";
        pub const PAYMENT_DISPUTE_EXEMPT: &str = "PAYMENT_DISPUTE_EXEMPT";
        pub const PAYMENT_DISPUTE_REVIEW_CLOSED: &str = "PAYMENT_DISPUTE_REVIEW_CLOSED";
        pub const PAYMENT_DISPUTE_WARNING_TOO_LATE: &str = "PAYMENT_DISPUTE_WARNING_TOO_LATE";
        pub const UNKNOWN_PAYMENT_DISPUTE_REVIEW: &str = "UNKNOWN_PAYMENT_DISPUTE_REVIEW";
        pub const UNKNOWN_OPERATOR_PASS_PURCHASE: &str = "UNKNOWN_OPERATOR_PASS_PURCHASE";
        pub const SUDO_MODE_REQUIRED: &str = "SUDO_MODE_REQUIRED";
        pub const SYNCED_PREFERENCES_CONFLICT: &str = "SYNCED_PREFERENCES_CONFLICT";
        pub const TAG_ALREADY_TAKEN: &str = "TAG_ALREADY_TAKEN";
        pub const TEMPORARY_INVITE_REQUIRES_PRESENCE: &str = "TEMPORARY_INVITE_REQUIRES_PRESENCE";
        pub const TEST_HARNESS_DISABLED: &str = "TEST_HARNESS_DISABLED";
        pub const TEST_HARNESS_FORBIDDEN: &str = "TEST_HARNESS_FORBIDDEN";
        pub const THREAD_ALREADY_CREATED_FOR_MESSAGE: &str = "THREAD_ALREADY_CREATED_FOR_MESSAGE";
        pub const THREAD_ARCHIVED: &str = "THREAD_ARCHIVED";
        pub const THREAD_LOCKED: &str = "THREAD_LOCKED";
        pub const TWO_FA_ALREADY_ENABLED: &str = "TWO_FA_ALREADY_ENABLED";
        pub const TWO_FACTOR_REQUIRED: &str = "TWO_FACTOR_REQUIRED";
        pub const UNAUTHORIZED: &str = "UNAUTHORIZED";
        pub const UNCLAIMED_ACCOUNT_CANNOT_ACCEPT_FRIEND_REQUESTS: &str = "UNCLAIMED_ACCOUNT_CANNOT_ACCEPT_FRIEND_REQUESTS";
        pub const UNCLAIMED_ACCOUNT_CANNOT_ADD_REACTIONS: &str = "UNCLAIMED_ACCOUNT_CANNOT_ADD_REACTIONS";
        pub const UNCLAIMED_ACCOUNT_CANNOT_VOTE: &str = "UNCLAIMED_ACCOUNT_CANNOT_VOTE";
        pub const UNCLAIMED_ACCOUNT_CANNOT_CREATE_APPLICATIONS: &str = "UNCLAIMED_ACCOUNT_CANNOT_CREATE_APPLICATIONS";
        pub const UNCLAIMED_ACCOUNT_CANNOT_CREATE_GUILDS: &str = "UNCLAIMED_ACCOUNT_CANNOT_CREATE_GUILDS";
        pub const UNCLAIMED_ACCOUNT_CANNOT_JOIN_GROUP_DMS: &str = "UNCLAIMED_ACCOUNT_CANNOT_JOIN_GROUP_DMS";
        pub const UNCLAIMED_ACCOUNT_CANNOT_JOIN_ONE_ON_ONE_VOICE_CALLS: &str = "UNCLAIMED_ACCOUNT_CANNOT_JOIN_ONE_ON_ONE_VOICE_CALLS";
        pub const UNCLAIMED_ACCOUNT_CANNOT_JOIN_VOICE_CHANNELS: &str = "UNCLAIMED_ACCOUNT_CANNOT_JOIN_VOICE_CHANNELS";
        pub const UNCLAIMED_ACCOUNT_CANNOT_MAKE_PURCHASES: &str = "UNCLAIMED_ACCOUNT_CANNOT_MAKE_PURCHASES";
        pub const UNCLAIMED_ACCOUNT_CANNOT_SEND_DIRECT_MESSAGES: &str = "UNCLAIMED_ACCOUNT_CANNOT_SEND_DIRECT_MESSAGES";
        pub const UNCLAIMED_ACCOUNT_CANNOT_SEND_FRIEND_REQUESTS: &str = "UNCLAIMED_ACCOUNT_CANNOT_SEND_FRIEND_REQUESTS";
        pub const UNCLAIMED_ACCOUNT_CANNOT_SEND_MESSAGES: &str = "UNCLAIMED_ACCOUNT_CANNOT_SEND_MESSAGES";
        pub const UNCLAIMED_ACCOUNT_CANNOT_SUBMIT_REPORTS: &str = "UNCLAIMED_ACCOUNT_CANNOT_SUBMIT_REPORTS";
        pub const UNKNOWN_BADGE: &str = "UNKNOWN_BADGE";
        pub const UNKNOWN_BAN: &str = "UNKNOWN_BAN";
        pub const UNKNOWN_CHANNEL: &str = "UNKNOWN_CHANNEL";
        pub const UNKNOWN_CONNECTION_PROVIDER: &str = "UNKNOWN_CONNECTION_PROVIDER";
        pub const UNKNOWN_EMOJI: &str = "UNKNOWN_EMOJI";
        pub const UNKNOWN_ENFORCEMENT_DECISION: &str = "UNKNOWN_ENFORCEMENT_DECISION";
        pub const UNKNOWN_FAVORITE_MEME: &str = "UNKNOWN_FAVORITE_MEME";
        pub const UNKNOWN_FORUM_TAG: &str = "UNKNOWN_FORUM_TAG";
        pub const UNKNOWN_GIFT_CODE: &str = "UNKNOWN_GIFT_CODE";
        pub const UNKNOWN_GUILD: &str = "UNKNOWN_GUILD";
        pub const UNKNOWN_HARVEST: &str = "UNKNOWN_HARVEST";
        pub const UNKNOWN_INVITE: &str = "UNKNOWN_INVITE";
        pub const UNKNOWN_MEMBER: &str = "UNKNOWN_MEMBER";
        pub const UNKNOWN_MESSAGE: &str = "UNKNOWN_MESSAGE";
        pub const UNKNOWN_POLL_ANSWER: &str = "UNKNOWN_POLL_ANSWER";
        pub const UNKNOWN_ORIGIN_HANDOFF: &str = "UNKNOWN_ORIGIN_HANDOFF";
        pub const UNKNOWN_PASSKEY_BRIDGE: &str = "UNKNOWN_PASSKEY_BRIDGE";
        pub const UNKNOWN_PASSKEY_MIGRATION: &str = "UNKNOWN_PASSKEY_MIGRATION";
        pub const UNKNOWN_REPORT: &str = "UNKNOWN_REPORT";
        pub const UNKNOWN_ROLE: &str = "UNKNOWN_ROLE";
        pub const UNKNOWN_STICKER: &str = "UNKNOWN_STICKER";
        pub const UNKNOWN_THREAD_MEMBER: &str = "UNKNOWN_THREAD_MEMBER";
        pub const UNKNOWN_USER_FLAG: &str = "UNKNOWN_USER_FLAG";
        pub const UNKNOWN_USER: &str = "UNKNOWN_USER";
        pub const UNKNOWN_VOICE_REGION: &str = "UNKNOWN_VOICE_REGION";
        pub const UNKNOWN_VOICE_SERVER: &str = "UNKNOWN_VOICE_SERVER";
        pub const UNKNOWN_WEBAUTHN_CREDENTIAL: &str = "UNKNOWN_WEBAUTHN_CREDENTIAL";
        pub const UNKNOWN_APPLICATION: &str = "UNKNOWN_APPLICATION";
        pub const UNKNOWN_WEBHOOK: &str = "UNKNOWN_WEBHOOK";
        pub const WEBHOOK_FORUM_TARGET_CONFLICT: &str = "WEBHOOK_FORUM_TARGET_CONFLICT";
        pub const WEBHOOK_FORUM_TARGET_REQUIRED: &str = "WEBHOOK_FORUM_TARGET_REQUIRED";
        pub const WEBHOOK_SERVICE_FORUM_UNSUPPORTED: &str = "WEBHOOK_SERVICE_FORUM_UNSUPPORTED";
        pub const WEBHOOK_THREAD_NAME_REQUIRES_FORUM: &str = "WEBHOOK_THREAD_NAME_REQUIRES_FORUM";
        pub const USERNAME_NOT_AVAILABLE: &str = "USERNAME_NOT_AVAILABLE";
        pub const USERNAME_SIGN_IN_ONLY: &str = "USERNAME_SIGN_IN_ONLY";
        pub const UPDATE_FAILED: &str = "UPDATE_FAILED";
        pub const USER_BANNED_FROM_GUILD: &str = "USER_BANNED_FROM_GUILD";
        pub const USER_IP_BANNED_FROM_GUILD: &str = "USER_IP_BANNED_FROM_GUILD";
        pub const USER_NOT_IN_VOICE: &str = "USER_NOT_IN_VOICE";
        pub const USER_OWNS_GUILDS: &str = "USER_OWNS_GUILDS";
        pub const VALIDATION_ERROR: &str = "VALIDATION_ERROR";
        pub const VOICE_CHANNEL_FULL: &str = "VOICE_CHANNEL_FULL";
        pub const VOICE_JOIN_ENDPOINT_INVALID: &str = "VOICE_JOIN_ENDPOINT_INVALID";
        pub const VOICE_JOIN_ENDPOINT_UNREACHABLE: &str = "VOICE_JOIN_ENDPOINT_UNREACHABLE";
        pub const VOICE_JOIN_KEY_MISMATCH: &str = "VOICE_JOIN_KEY_MISMATCH";
        pub const VOICE_JOIN_TOKEN_BUSY: &str = "VOICE_JOIN_TOKEN_BUSY";
        pub const VOICE_JOIN_TOKEN_INVALID: &str = "VOICE_JOIN_TOKEN_INVALID";
        pub const VOICE_NODE_SIGNATURE_INVALID: &str = "VOICE_NODE_SIGNATURE_INVALID";
        pub const VOICE_NODE_TOKEN_EXPIRED: &str = "VOICE_NODE_TOKEN_EXPIRED";
        pub const VOICE_NODE_UNKNOWN: &str = "VOICE_NODE_UNKNOWN";
        pub const VOICE_SERVER_API_KEY_IN_USE: &str = "VOICE_SERVER_API_KEY_IN_USE";
        pub const VOICE_SERVER_ID_IN_USE: &str = "VOICE_SERVER_ID_IN_USE";
        pub const WEBAUTHN_CREDENTIAL_LIMIT_REACHED: &str = "WEBAUTHN_CREDENTIAL_LIMIT_REACHED";
        pub const ACCOUNT_VERIFICATION_REQUIRED: &str = "ACCOUNT_VERIFICATION_REQUIRED";
        pub const DATE_OF_BIRTH_REQUIRED: &str = "DATE_OF_BIRTH_REQUIRED";
        pub const DATE_OF_BIRTH_ALREADY_SET: &str = "DATE_OF_BIRTH_ALREADY_SET";
        pub const ACCOUNT_BELOW_MINIMUM_AGE: &str = "ACCOUNT_BELOW_MINIMUM_AGE";
        pub const UNKNOWN_SIGN_IN_TICKET: &str = "UNKNOWN_SIGN_IN_TICKET";
        pub const INVALID_SIGN_IN_CODE: &str = "INVALID_SIGN_IN_CODE";
        pub const SIGN_IN_CODE_EXPIRED: &str = "SIGN_IN_CODE_EXPIRED";
        pub const EMAIL_CODE_RESEND_COOLDOWN: &str = "EMAIL_CODE_RESEND_COOLDOWN";
        pub const EMAIL_CODES_UNAVAILABLE: &str = "EMAIL_CODES_UNAVAILABLE";
        pub const PASSWORD_SIGN_IN_REQUIRED: &str = "PASSWORD_SIGN_IN_REQUIRED";
        pub const SUDO_SECOND_FACTOR_REQUIRED: &str = "SUDO_SECOND_FACTOR_REQUIRED";
        pub const INSTANT_ACCOUNTS_DISABLED: &str = "INSTANT_ACCOUNTS_DISABLED";
        pub const UNKNOWN_ACCOUNT_HANDOFF: &str = "UNKNOWN_ACCOUNT_HANDOFF";
        pub const INVALID_ACCOUNT_HANDOFF_NONCE: &str = "INVALID_ACCOUNT_HANDOFF_NONCE";
        pub const ACCOUNT_ALREADY_CLAIMED: &str = "ACCOUNT_ALREADY_CLAIMED";
        pub const USE_CLAIM_ROUTE: &str = "USE_CLAIM_ROUTE";
        pub const PASSWORD_REQUIRED_TO_CLAIM: &str = "PASSWORD_REQUIRED_TO_CLAIM";
        pub const GUILD_VISITS_DISABLED: &str = "GUILD_VISITS_DISABLED";
        pub const GUILD_VISIT_AGE_RESTRICTED: &str = "GUILD_VISIT_AGE_RESTRICTED";
        pub const GUILD_VISIT_NOT_FOUND: &str = "GUILD_VISIT_NOT_FOUND";
        pub const CHANNEL_MUST_BE_STAGE: &str = "CHANNEL_MUST_BE_STAGE";
        pub const STAGE_ALREADY_OPEN: &str = "STAGE_ALREADY_OPEN";
        pub const UNKNOWN_STAGE_INSTANCE: &str = "UNKNOWN_STAGE_INSTANCE";
        pub const UNKNOWN_VOICE_STATE: &str = "UNKNOWN_VOICE_STATE";
        pub const USER_NOT_IN_STAGE: &str = "USER_NOT_IN_STAGE";
        pub const STAGE_SPEAKERS_FULL: &str = "STAGE_SPEAKERS_FULL";
        pub const STAGE_REQUEST_QUEUE_FULL: &str = "STAGE_REQUEST_QUEUE_FULL";
        pub const STAGE_FULL: &str = "STAGE_FULL";
        pub const STAGE_PRIVACY_LEVEL_UNSUPPORTED: &str = "STAGE_PRIVACY_LEVEL_UNSUPPORTED";
        pub const UNKNOWN_GUILD_SCHEDULED_EVENT: &str = "UNKNOWN_GUILD_SCHEDULED_EVENT";
        pub const REQUEST_TO_SPEAK_TIMESTAMP_INVALID: &str = "REQUEST_TO_SPEAK_TIMESTAMP_INVALID";
        pub const CANNOT_CHANGE_CHANNEL_TYPE: &str = "CANNOT_CHANGE_CHANNEL_TYPE";
        pub const STAGE_CHANNELS_UNAVAILABLE: &str = "STAGE_CHANNELS_UNAVAILABLE";
        pub const SELF_ASSIGNABLE_ROLES_UNAVAILABLE: &str = "SELF_ASSIGNABLE_ROLES_UNAVAILABLE";
        pub const STAGE_CLIENT_UNSUPPORTED: &str = "STAGE_CLIENT_UNSUPPORTED";
        pub const STAGE_UNAVAILABLE: &str = "STAGE_UNAVAILABLE";
        pub const ENTRIES: &[(&str, &str)] = &[("ACCESS_DENIED", ACCESS_DENIED), ("ANNOUNCEMENT_CHANNEL_REQUIRED", ANNOUNCEMENT_CHANNEL_REQUIRED), ("BAD_GATEWAY", BAD_GATEWAY), ("BAD_REQUEST", BAD_REQUEST), ("BLUESKY_OAUTH_AUTHORIZATION_FAILED", BLUESKY_OAUTH_AUTHORIZATION_FAILED), ("BLUESKY_OAUTH_NOT_ENABLED", BLUESKY_OAUTH_NOT_ENABLED), ("ACCOUNT_LIMITED", ACCOUNT_LIMITED), ("ACCOUNT_IDENTITY_LOCKED", ACCOUNT_IDENTITY_LOCKED), ("ACCOUNT_SUSPENDED_PERMANENTLY", ACCOUNT_SUSPENDED_PERMANENTLY), ("ACCOUNT_SUSPENDED_TEMPORARILY", ACCOUNT_SUSPENDED_TEMPORARILY), ("ACCOUNT_TOO_NEW_FOR_GUILD", ACCOUNT_TOO_NEW_FOR_GUILD), ("ACLS_MUST_BE_NON_EMPTY", ACLS_MUST_BE_NON_EMPTY), ("ADMIN_API_KEY_NOT_FOUND", ADMIN_API_KEY_NOT_FOUND), ("ALREADY_FRIENDS", ALREADY_FRIENDS), ("PLAY_INTEGRITY_APP_NOT_RECOGNIZED", PLAY_INTEGRITY_APP_NOT_RECOGNIZED), ("BOTS_CANNOT_CREATE_GUILDS", BOTS_CANNOT_CREATE_GUILDS), ("BOTS_CANNOT_SEND_FRIEND_REQUESTS", BOTS_CANNOT_SEND_FRIEND_REQUESTS), ("BOTS_CANNOT_VOTE", BOTS_CANNOT_VOTE), ("BOT_ALREADY_IN_GUILD", BOT_ALREADY_IN_GUILD), ("BOT_IS_PRIVATE", BOT_IS_PRIVATE), ("BOT_USER_AUTH_ENDPOINT_ACCESS_DENIED", BOT_USER_AUTH_ENDPOINT_ACCESS_DENIED), ("BOT_USER_AUTH_SESSION_CREATION_DENIED", BOT_USER_AUTH_SESSION_CREATION_DENIED), ("BOT_USER_GENERATION_FAILED", BOT_USER_GENERATION_FAILED), ("BOT_USER_NOT_FOUND", BOT_USER_NOT_FOUND), ("CALL_ALREADY_EXISTS", CALL_ALREADY_EXISTS), ("CANNOT_EDIT_OTHER_USER_MESSAGE", CANNOT_EDIT_OTHER_USER_MESSAGE), ("CANNOT_EDIT_POLL_MESSAGE", CANNOT_EDIT_POLL_MESSAGE), ("CANNOT_END_OTHER_USERS_POLL", CANNOT_END_OTHER_USERS_POLL), ("CANNOT_EXECUTE_ON_DM", CANNOT_EXECUTE_ON_DM), ("CANNOT_BLOCK_SYSTEM_USER", CANNOT_BLOCK_SYSTEM_USER), ("CANNOT_FORWARD_POLL", CANNOT_FORWARD_POLL), ("CANNOT_MODIFY_SYSTEM_WEBHOOK", CANNOT_MODIFY_SYSTEM_WEBHOOK), ("CANNOT_REDEEM_PLUTONIUM_WITH_VISIONARY", CANNOT_REDEEM_PLUTONIUM_WITH_VISIONARY), ("CANNOT_REPORT_GUILD", CANNOT_REPORT_GUILD), ("CANNOT_REPORT_OWN_GUILD", CANNOT_REPORT_OWN_GUILD), ("CANNOT_REPORT_OWN_MESSAGE", CANNOT_REPORT_OWN_MESSAGE), ("CANNOT_REPORT_YOURSELF", CANNOT_REPORT_YOURSELF), ("CANNOT_SELECT_MULTIPLE_ANSWERS", CANNOT_SELECT_MULTIPLE_ANSWERS), ("CANNOT_SEND_EMPTY_MESSAGE", CANNOT_SEND_EMPTY_MESSAGE), ("CANNOT_SEND_FRIEND_REQUEST_TO_BLOCKED_USER", CANNOT_SEND_FRIEND_REQUEST_TO_BLOCKED_USER), ("CANNOT_SEND_FRIEND_REQUEST_TO_SELF", CANNOT_SEND_FRIEND_REQUEST_TO_SELF), ("CANNOT_SEND_MESSAGES_IN_NON_TEXT_CHANNEL", CANNOT_SEND_MESSAGES_IN_NON_TEXT_CHANNEL), ("CANNOT_SEND_MESSAGES_TO_USER", CANNOT_SEND_MESSAGES_TO_USER), ("CANNOT_SEND_POLL_IN_CHANNEL", CANNOT_SEND_POLL_IN_CHANNEL), ("CANNOT_SEND_POLL_IN_PERSONAL_NOTES", CANNOT_SEND_POLL_IN_PERSONAL_NOTES), ("CANNOT_TRANSFER_OWNERSHIP_TO_BOT", CANNOT_TRANSFER_OWNERSHIP_TO_BOT), ("CAPTCHA_REQUIRED", CAPTCHA_REQUIRED), ("CHANNEL_ALREADY_FOLLOWED", CHANNEL_ALREADY_FOLLOWED), ("CHANNEL_HAS_FOLLOWED_CHANNELS", CHANNEL_HAS_FOLLOWED_CHANNELS), ("CHANNEL_HAS_THREADS", CHANNEL_HAS_THREADS), ("CHANNEL_TYPE_CONVERSION_NOT_SUPPORTED", CHANNEL_TYPE_CONVERSION_NOT_SUPPORTED), ("CLIENT_UPDATE_REQUIRED", CLIENT_UPDATE_REQUIRED), ("COMMUNICATION_DISABLED", COMMUNICATION_DISABLED), ("COMMUNITY_MEMBER_DMS_DISABLED", COMMUNITY_MEMBER_DMS_DISABLED), ("CONNECTION_ALREADY_EXISTS", CONNECTION_ALREADY_EXISTS), ("CONNECTION_INITIATION_TOKEN_INVALID", CONNECTION_INITIATION_TOKEN_INVALID), ("CONNECTION_INVALID_TYPE", CONNECTION_INVALID_TYPE), ("CONNECTION_LIMIT_REACHED", CONNECTION_LIMIT_REACHED), ("CONNECTION_NOT_FOUND", CONNECTION_NOT_FOUND), ("CONNECTION_VERIFICATION_FAILED", CONNECTION_VERIFICATION_FAILED), ("CONFLICT", CONFLICT), ("CONTENT_BLOCKED", CONTENT_BLOCKED), ("DELETION_FAILED", DELETION_FAILED), ("DISCOVERY_ALREADY_APPLIED", DISCOVERY_ALREADY_APPLIED), ("DISCOVERY_APPLICATION_ALREADY_REVIEWED", DISCOVERY_APPLICATION_ALREADY_REVIEWED), ("DISCOVERY_APPLICATION_NOT_FOUND", DISCOVERY_APPLICATION_NOT_FOUND), ("DISCOVERY_DISABLED", DISCOVERY_DISABLED), ("DISCOVERY_INSUFFICIENT_MEMBERS", DISCOVERY_INSUFFICIENT_MEMBERS), ("DISCOVERY_NOT_DISCOVERABLE", DISCOVERY_NOT_DISCOVERABLE), ("DISCRIMINATOR_REQUIRED", DISCRIMINATOR_REQUIRED), ("EMAIL_DELIVERY_OFF", EMAIL_DELIVERY_OFF), ("EMAIL_SERVICE_NOT_TESTABLE", EMAIL_SERVICE_NOT_TESTABLE), ("EMAIL_UNAVAILABLE_ON_INSTANCE", EMAIL_UNAVAILABLE_ON_INSTANCE), ("EMAIL_VERIFICATION_REQUIRED", EMAIL_VERIFICATION_REQUIRED), ("DIRECT_MESSAGE_EMAIL_VERIFICATION_REQUIRED", DIRECT_MESSAGE_EMAIL_VERIFICATION_REQUIRED), ("ENFORCEMENT_ACCOUNT_CLOSED", ENFORCEMENT_ACCOUNT_CLOSED), ("ENFORCEMENT_DECISION_ENDED", ENFORCEMENT_DECISION_ENDED), ("ENFORCEMENT_DECISION_OWNS_STATE", ENFORCEMENT_DECISION_OWNS_STATE), ("ENFORCEMENT_DECISION_REPLACED", ENFORCEMENT_DECISION_REPLACED), ("ENFORCEMENT_DELETION_STARTED", ENFORCEMENT_DELETION_STARTED), ("FOLLOW_TARGET_CONTENT_WARNING_REQUIRED", FOLLOW_TARGET_CONTENT_WARNING_REQUIRED), ("FOLLOW_TARGET_NOT_AGE_RESTRICTED", FOLLOW_TARGET_NOT_AGE_RESTRICTED), ("FRIEND_REQUEST_EMAIL_VERIFICATION_REQUIRED", FRIEND_REQUEST_EMAIL_VERIFICATION_REQUIRED), ("GUILD_CREATION_EMAIL_VERIFICATION_REQUIRED", GUILD_CREATION_EMAIL_VERIFICATION_REQUIRED), ("GUILD_CREATION_PERMISSION_REQUIRED", GUILD_CREATION_PERMISSION_REQUIRED), ("GUILD_EMAIL_VERIFICATION_REQUIRED", GUILD_EMAIL_VERIFICATION_REQUIRED), ("INVALID_FOLLOW_TARGET_CHANNEL", INVALID_FOLLOW_TARGET_CHANNEL), ("MESSAGE_ALREADY_CROSSPOSTED", MESSAGE_ALREADY_CROSSPOSTED), ("MESSAGE_CROSSPOST_RATE_LIMITED", MESSAGE_CROSSPOST_RATE_LIMITED), ("MESSAGE_NOT_CROSSPOSTABLE", MESSAGE_NOT_CROSSPOSTABLE), ("MFA_EMAIL_VERIFICATION_REQUIRED", MFA_EMAIL_VERIFICATION_REQUIRED), ("PROFILE_EMAIL_VERIFICATION_REQUIRED", PROFILE_EMAIL_VERIFICATION_REQUIRED), ("PUBLISHED_MESSAGE_EDIT_RATE_LIMITED", PUBLISHED_MESSAGE_EDIT_RATE_LIMITED), ("PURCHASE_EMAIL_VERIFICATION_REQUIRED", PURCHASE_EMAIL_VERIFICATION_REQUIRED), ("POLL_VOTE_EMAIL_VERIFICATION_REQUIRED", POLL_VOTE_EMAIL_VERIFICATION_REQUIRED), ("REACTION_EMAIL_VERIFICATION_REQUIRED", REACTION_EMAIL_VERIFICATION_REQUIRED), ("REPORT_EMAIL_VERIFICATION_REQUIRED", REPORT_EMAIL_VERIFICATION_REQUIRED), ("REGISTRATION_CLOSED", REGISTRATION_CLOSED), ("REGISTRATION_CREDENTIAL_REQUIRED", REGISTRATION_CREDENTIAL_REQUIRED), ("REGISTRATION_CREDENTIALS_REQUIRED", REGISTRATION_CREDENTIALS_REQUIRED), ("REGISTRATION_PENDING_APPROVAL", REGISTRATION_PENDING_APPROVAL), ("REGISTRATION_REJECTED", REGISTRATION_REJECTED), ("REGISTRATION_URL_INVALID", REGISTRATION_URL_INVALID), ("EXPLICIT_CONTENT_CANNOT_BE_SENT", EXPLICIT_CONTENT_CANNOT_BE_SENT), ("FEATURE_NOT_AVAILABLE_SELF_HOSTED", FEATURE_NOT_AVAILABLE_SELF_HOSTED), ("FEATURE_TEMPORARILY_DISABLED", FEATURE_TEMPORARILY_DISABLED), ("FILE_SIZE_TOO_LARGE", FILE_SIZE_TOO_LARGE), ("FORBIDDEN", FORBIDDEN), ("FORUM_TAG_NAMES_MUST_BE_UNIQUE", FORUM_TAG_NAMES_MUST_BE_UNIQUE), ("FORUM_TAG_REQUIRED", FORUM_TAG_REQUIRED), ("FRIEND_REQUEST_BLOCKED", FRIEND_REQUEST_BLOCKED), ("GATEWAY_TIMEOUT", GATEWAY_TIMEOUT), ("GENERAL_ERROR", GENERAL_ERROR), ("GONE", GONE), ("GIFT_CODE_ALREADY_REDEEMED", GIFT_CODE_ALREADY_REDEEMED), ("GIFT_CODE_COMMUNITY_MEMBERS_ONLY", GIFT_CODE_COMMUNITY_MEMBERS_ONLY), ("GIFT_CODE_NON_PREMIUM_ONLY", GIFT_CODE_NON_PREMIUM_ONLY), ("GIFT_CODE_RECIPIENT_ONLY", GIFT_CODE_RECIPIENT_ONLY), ("GIFT_LINK_EXPIRED", GIFT_LINK_EXPIRED), ("GUILD_TEMPLATE_INVALID", GUILD_TEMPLATE_INVALID), ("GUILD_VERIFICATION_REQUIRED", GUILD_VERIFICATION_REQUIRED), ("HANDOFF_ATTEMPTS_EXCEEDED", HANDOFF_ATTEMPTS_EXCEEDED), ("HANDOFF_CODE_ALREADY_USED", HANDOFF_CODE_ALREADY_USED), ("HANDOFF_CODE_EXPIRED", HANDOFF_CODE_EXPIRED), ("HARVEST_EXPIRED", HARVEST_EXPIRED), ("HARVEST_FAILED", HARVEST_FAILED), ("HARVEST_NOT_READY", HARVEST_NOT_READY), ("HIDE_MEDIA_DOWNLOAD_OPTION_MEDIA_ONLY", HIDE_MEDIA_DOWNLOAD_OPTION_MEDIA_ONLY), ("INTERNAL_SERVER_ERROR", INTERNAL_SERVER_ERROR), ("INVALID_ACLS_FORMAT", INVALID_ACLS_FORMAT), ("INVALID_API_ORIGIN", INVALID_API_ORIGIN), ("INVALID_AUTH_TOKEN", INVALID_AUTH_TOKEN), ("INVALID_BOT_FLAG", INVALID_BOT_FLAG), ("INVALID_CAPTCHA", INVALID_CAPTCHA), ("INVALID_CHANNEL_TYPE_FOR_CALL", INVALID_CHANNEL_TYPE_FOR_CALL), ("INVALID_CHANNEL_TYPE", INVALID_CHANNEL_TYPE), ("INVALID_DSA_REPORT_TARGET", INVALID_DSA_REPORT_TARGET), ("INVALID_DSA_TICKET", INVALID_DSA_TICKET), ("INVALID_DSA_VERIFICATION_CODE", INVALID_DSA_VERIFICATION_CODE), ("INVALID_FLAGS_FORMAT", INVALID_FLAGS_FORMAT), ("INVALID_FORM_BODY", INVALID_FORM_BODY), ("INVALID_HANDOFF_CODE", INVALID_HANDOFF_CODE), ("INVALID_ORIGIN_HANDOFF_NONCE", INVALID_ORIGIN_HANDOFF_NONCE), ("INVALID_PASSKEY_BRIDGE_NONCE", INVALID_PASSKEY_BRIDGE_NONCE), ("INVALID_PERMISSIONS_INTEGER", INVALID_PERMISSIONS_INTEGER), ("INVALID_PERMISSIONS_NEGATIVE", INVALID_PERMISSIONS_NEGATIVE), ("INVALID_REPORT_FLOW_ANSWERS", INVALID_REPORT_FLOW_ANSWERS), ("INVALID_REQUEST", INVALID_REQUEST), ("INVALID_STREAM_KEY_FORMAT", INVALID_STREAM_KEY_FORMAT), ("INVALID_STREAM_THUMBNAIL_PAYLOAD", INVALID_STREAM_THUMBNAIL_PAYLOAD), ("INVALID_SYSTEM_FLAG", INVALID_SYSTEM_FLAG), ("INVALID_TIMESTAMP", INVALID_TIMESTAMP), ("INVALID_TOKEN", INVALID_TOKEN), ("INVALID_THREAD_NOTIFICATION_SETTINGS", INVALID_THREAD_NOTIFICATION_SETTINGS), ("INVALID_WEBAUTHN_AUTHENTICATION_COUNTER", INVALID_WEBAUTHN_AUTHENTICATION_COUNTER), ("INVALID_WEBAUTHN_CREDENTIAL_COUNTER", INVALID_WEBAUTHN_CREDENTIAL_COUNTER), ("INVALID_WEBAUTHN_CREDENTIAL", INVALID_WEBAUTHN_CREDENTIAL), ("INVALID_WEBAUTHN_PUBLIC_KEY_FORMAT", INVALID_WEBAUTHN_PUBLIC_KEY_FORMAT), ("INVITES_DISABLED", INVITES_DISABLED), ("IP_AUTHORIZATION_REQUIRED", IP_AUTHORIZATION_REQUIRED), ("IP_AUTHORIZATION_RESEND_COOLDOWN", IP_AUTHORIZATION_RESEND_COOLDOWN), ("IP_AUTHORIZATION_RESEND_LIMIT_EXCEEDED", IP_AUTHORIZATION_RESEND_LIMIT_EXCEEDED), ("GLOBAL_IP_BANNED", GLOBAL_IP_BANNED), ("GLOBAL_IP_TEMPORARILY_BANNED", GLOBAL_IP_TEMPORARILY_BANNED), ("GLOBAL_NETWORK_NOT_ALLOWED", GLOBAL_NETWORK_NOT_ALLOWED), ("IP_BAN_DECLINED", IP_BAN_DECLINED), ("IP_BAN_LINKED_TO_DECISION", IP_BAN_LINKED_TO_DECISION), ("MAX_APPLICATIONS", MAX_APPLICATIONS), ("MAX_BADGES", MAX_BADGES), ("MAX_BOOKMARKS", MAX_BOOKMARKS), ("MAX_ACTIVE_THREADS", MAX_ACTIVE_THREADS), ("MAX_CATEGORY_CHANNELS", MAX_CATEGORY_CHANNELS), ("MAX_EMOJIS", MAX_EMOJIS), ("MAX_FAVORITE_MEMES", MAX_FAVORITE_MEMES), ("MAX_FRIENDS", MAX_FRIENDS), ("MAX_FORUM_TAGS", MAX_FORUM_TAGS), ("MAX_GROUP_DM_RECIPIENTS", MAX_GROUP_DM_RECIPIENTS), ("MAX_GROUP_DMS", MAX_GROUP_DMS), ("GROUP_DM_RECIPIENTS_NOT_ADDABLE", GROUP_DM_RECIPIENTS_NOT_ADDABLE), ("GROUP_DM_MATURE_CONTENT_INELIGIBLE", GROUP_DM_MATURE_CONTENT_INELIGIBLE), ("MAX_GUILD_CHANNELS", MAX_GUILD_CHANNELS), ("MAX_GUILD_MEMBERS", MAX_GUILD_MEMBERS), ("MAX_GUILD_ROLES", MAX_GUILD_ROLES), ("MAX_GUILDS", MAX_GUILDS), ("MAX_PINNED_THREADS_IN_FORUM", MAX_PINNED_THREADS_IN_FORUM), ("MAX_INVITES", MAX_INVITES), ("MAX_POLL_VOTES", MAX_POLL_VOTES), ("MAX_REACTIONS", MAX_REACTIONS), ("MAX_SELF_ASSIGNED_ROLES", MAX_SELF_ASSIGNED_ROLES), ("MAX_STICKERS", MAX_STICKERS), ("MAX_THREAD_MEMBERS", MAX_THREAD_MEMBERS), ("MAX_WEBHOOKS_PER_CHANNEL", MAX_WEBHOOKS_PER_CHANNEL), ("MAX_WEBHOOKS_PER_GUILD", MAX_WEBHOOKS_PER_GUILD), ("MEDIA_METADATA_ERROR", MEDIA_METADATA_ERROR), ("METHOD_NOT_ALLOWED", METHOD_NOT_ALLOWED), ("MISSING_ACCESS", MISSING_ACCESS), ("MISSING_ACL", MISSING_ACL), ("MISSING_AUTHORIZATION", MISSING_AUTHORIZATION), ("MISSING_OAUTH_SCOPE", MISSING_OAUTH_SCOPE), ("MISSING_PERMISSIONS", MISSING_PERMISSIONS), ("NO_ACTIVE_CALL", NO_ACTIVE_CALL), ("NO_ACTIVE_SUBSCRIPTION", NO_ACTIVE_SUBSCRIPTION), ("NO_TAGS_AVAILABLE_TO_NON_MODERATORS", NO_TAGS_AVAILABLE_TO_NON_MODERATORS), ("NOT_FOUND", NOT_FOUND), ("NOT_IMPLEMENTED", NOT_IMPLEMENTED), ("NO_PASSKEYS_REGISTERED", NO_PASSKEYS_REGISTERED), ("NO_PENDING_DELETION", NO_PENDING_DELETION), ("NO_USERS_WITH_FLUXERTAG_EXIST", NO_USERS_WITH_FLUXERTAG_EXIST), ("NOT_A_BOT_APPLICATION", NOT_A_BOT_APPLICATION), ("NOT_A_POLL_MESSAGE", NOT_A_POLL_MESSAGE), ("NOT_FRIENDS_WITH_USER", NOT_FRIENDS_WITH_USER), ("NSFW_CONTENT_AGE_RESTRICTED", NSFW_CONTENT_AGE_RESTRICTED), ("PASSKEY_AUTHENTICATION_FAILED", PASSKEY_AUTHENTICATION_FAILED), ("PASSKEY_CONFIRMATION_REQUIRED", PASSKEY_CONFIRMATION_REQUIRED), ("POLL_EXPIRED", POLL_EXPIRED), ("POLLS_UNAVAILABLE", POLLS_UNAVAILABLE), ("PREMIUM_PURCHASE_BLOCKED", PREMIUM_PURCHASE_BLOCKED), ("PREVIEW_MUST_BE_JPEG", PREVIEW_MUST_BE_JPEG), ("PROCESSING_FAILED", PROCESSING_FAILED), ("RATE_LIMITED", RATE_LIMITED), ("REPORT_ALREADY_RESOLVED", REPORT_ALREADY_RESOLVED), ("REPORT_BANNED", REPORT_BANNED), ("REPORT_FLOW_OUTDATED", REPORT_FLOW_OUTDATED), ("REPORT_UNDER_LEGAL_HOLD", REPORT_UNDER_LEGAL_HOLD), ("RESPONSE_VALIDATION_ERROR", RESPONSE_VALIDATION_ERROR), ("RESOURCE_LOCKED", RESOURCE_LOCKED), ("SERVICE_UNAVAILABLE", SERVICE_UNAVAILABLE), ("SESSION_TOKEN_MISMATCH", SESSION_TOKEN_MISMATCH), ("SINGLE_COMMUNITY_CANNOT_CREATE_GUILDS", SINGLE_COMMUNITY_CANNOT_CREATE_GUILDS), ("SINGLE_COMMUNITY_CANNOT_DELETE", SINGLE_COMMUNITY_CANNOT_DELETE), ("SINGLE_COMMUNITY_CANNOT_LEAVE", SINGLE_COMMUNITY_CANNOT_LEAVE), ("INSTANCE_POLICY_TRANSITION_NOT_ALLOWED", INSTANCE_POLICY_TRANSITION_NOT_ALLOWED), ("SLOWMODE_RATE_LIMITED", SLOWMODE_RATE_LIMITED), ("SEARCH_INDEX_NOT_READY", SEARCH_INDEX_NOT_READY), ("SSO_PROVIDER_UNAVAILABLE", SSO_PROVIDER_UNAVAILABLE), ("SSO_REQUIRED", SSO_REQUIRED), ("LOCAL_SIGN_IN_METHOD_REQUIRED", LOCAL_SIGN_IN_METHOD_REQUIRED), ("STREAM_KEY_CHANNEL_MISMATCH", STREAM_KEY_CHANNEL_MISMATCH), ("STREAM_KEY_SCOPE_MISMATCH", STREAM_KEY_SCOPE_MISMATCH), ("STRIPE_BILLING_CYCLE_CHANGE_NEEDS_RESUBSCRIBE", STRIPE_BILLING_CYCLE_CHANGE_NEEDS_RESUBSCRIBE), ("STRIPE_ERROR", STRIPE_ERROR), ("STRIPE_GIFT_REDEMPTION_IN_PROGRESS", STRIPE_GIFT_REDEMPTION_IN_PROGRESS), ("STRIPE_INVALID_PRODUCT", STRIPE_INVALID_PRODUCT), ("STRIPE_INVALID_PRODUCT_CONFIGURATION", STRIPE_INVALID_PRODUCT_CONFIGURATION), ("STRIPE_NO_ACTIVE_SUBSCRIPTION", STRIPE_NO_ACTIVE_SUBSCRIPTION), ("STRIPE_NO_PURCHASE_HISTORY", STRIPE_NO_PURCHASE_HISTORY), ("STRIPE_REFUND_OUTSIDE_WINDOW", STRIPE_REFUND_OUTSIDE_WINDOW), ("STRIPE_REFUND_COOLDOWN_ACTIVE", STRIPE_REFUND_COOLDOWN_ACTIVE), ("STRIPE_NO_SUBSCRIPTION", STRIPE_NO_SUBSCRIPTION), ("STRIPE_PAYMENT_NOT_AVAILABLE", STRIPE_PAYMENT_NOT_AVAILABLE), ("STRIPE_SUBSCRIPTION_ALREADY_CANCELING", STRIPE_SUBSCRIPTION_ALREADY_CANCELING), ("STRIPE_SUBSCRIPTION_NOT_CANCELING", STRIPE_SUBSCRIPTION_NOT_CANCELING), ("STRIPE_WEBHOOK_NOT_AVAILABLE", STRIPE_WEBHOOK_NOT_AVAILABLE), ("STRIPE_WEBHOOK_SIGNATURE_INVALID", STRIPE_WEBHOOK_SIGNATURE_INVALID), ("STRIPE_WEBHOOK_SIGNATURE_MISSING", STRIPE_WEBHOOK_SIGNATURE_MISSING), ("DIRECT_MESSAGES_DISABLED", DIRECT_MESSAGES_DISABLED), ("FRIENDS_DISABLED", FRIENDS_DISABLED), ("PERSONAL_NOTES_DISABLED", PERSONAL_NOTES_DISABLED), ("NEW_CONVERSATIONS_LIMITED", NEW_CONVERSATIONS_LIMITED), ("OPERATOR_PASS_DELIVERY_CONSENT_REQUIRED", OPERATOR_PASS_DELIVERY_CONSENT_REQUIRED), ("OPERATOR_PASS_CERTIFICATE_NAME_REJECTED", OPERATOR_PASS_CERTIFICATE_NAME_REJECTED), ("OPERATOR_PASS_AGE_CONFIRMATION_REQUIRED", OPERATOR_PASS_AGE_CONFIRMATION_REQUIRED), ("OPERATOR_PASS_OFFER_UNAVAILABLE", OPERATOR_PASS_OFFER_UNAVAILABLE), ("OPERATOR_PASS_OFFER_BUSY", OPERATOR_PASS_OFFER_BUSY), ("OPERATOR_PASS_RECIPIENT_NOT_FRIEND", OPERATOR_PASS_RECIPIENT_NOT_FRIEND), ("OPERATOR_PASS_NOT_TRANSFERABLE", OPERATOR_PASS_NOT_TRANSFERABLE), ("OPERATOR_PASS_LAST_PASS_CONFIRMATION_REQUIRED", OPERATOR_PASS_LAST_PASS_CONFIRMATION_REQUIRED), ("UNKNOWN_OPERATOR_PASS_OFFER", UNKNOWN_OPERATOR_PASS_OFFER), ("UNKNOWN_OPERATOR_PASS_UNIT", UNKNOWN_OPERATOR_PASS_UNIT), ("OPERATOR_PASS_WALL_NAME_REQUIRED", OPERATOR_PASS_WALL_NAME_REQUIRED), ("OPERATOR_PASS_WALL_NAME_REJECTED", OPERATOR_PASS_WALL_NAME_REJECTED), ("OPERATOR_PASS_WALL_QUOTE_INVALID", OPERATOR_PASS_WALL_QUOTE_INVALID), ("OPERATOR_PASS_WALL_QUOTE_REJECTED", OPERATOR_PASS_WALL_QUOTE_REJECTED), ("OPERATOR_PASS_NOT_HELD", OPERATOR_PASS_NOT_HELD), ("UNKNOWN_OPERATOR_PASS_WALL_ENTRY", UNKNOWN_OPERATOR_PASS_WALL_ENTRY), ("OPERATOR_PASS_RELEASE_ALREADY_PUBLISHED", OPERATOR_PASS_RELEASE_ALREADY_PUBLISHED), ("OPERATOR_PASS_RELEASE_NOT_READY", OPERATOR_PASS_RELEASE_NOT_READY), ("UNKNOWN_OPERATOR_PASS_RELEASE_ENTRY", UNKNOWN_OPERATOR_PASS_RELEASE_ENTRY), ("OPERATOR_PASS_PRICE_CHANGED", OPERATOR_PASS_PRICE_CHANGED), ("OPERATOR_PASS_REMOVAL_LIMITED_FIRST", OPERATOR_PASS_REMOVAL_LIMITED_FIRST), ("OPERATOR_PASS_REMOVAL_NOTICE_REQUIRED", OPERATOR_PASS_REMOVAL_NOTICE_REQUIRED), ("OPERATOR_PASS_EMAIL_UNDELIVERABLE", OPERATOR_PASS_EMAIL_UNDELIVERABLE), ("OPERATOR_PASS_REMOVED", OPERATOR_PASS_REMOVED), ("OPERATOR_PASS_TERMS_NOT_ACCEPTED", OPERATOR_PASS_TERMS_NOT_ACCEPTED), ("OPERATOR_PASS_VISIONARY_UNAVAILABLE", OPERATOR_PASS_VISIONARY_UNAVAILABLE), ("OPERATOR_PASS_WITHDRAWAL_UNAVAILABLE", OPERATOR_PASS_WITHDRAWAL_UNAVAILABLE), ("PAYMENT_DISPUTE_EXEMPT", PAYMENT_DISPUTE_EXEMPT), ("PAYMENT_DISPUTE_REVIEW_CLOSED", PAYMENT_DISPUTE_REVIEW_CLOSED), ("PAYMENT_DISPUTE_WARNING_TOO_LATE", PAYMENT_DISPUTE_WARNING_TOO_LATE), ("UNKNOWN_PAYMENT_DISPUTE_REVIEW", UNKNOWN_PAYMENT_DISPUTE_REVIEW), ("UNKNOWN_OPERATOR_PASS_PURCHASE", UNKNOWN_OPERATOR_PASS_PURCHASE), ("SUDO_MODE_REQUIRED", SUDO_MODE_REQUIRED), ("SYNCED_PREFERENCES_CONFLICT", SYNCED_PREFERENCES_CONFLICT), ("TAG_ALREADY_TAKEN", TAG_ALREADY_TAKEN), ("TEMPORARY_INVITE_REQUIRES_PRESENCE", TEMPORARY_INVITE_REQUIRES_PRESENCE), ("TEST_HARNESS_DISABLED", TEST_HARNESS_DISABLED), ("TEST_HARNESS_FORBIDDEN", TEST_HARNESS_FORBIDDEN), ("THREAD_ALREADY_CREATED_FOR_MESSAGE", THREAD_ALREADY_CREATED_FOR_MESSAGE), ("THREAD_ARCHIVED", THREAD_ARCHIVED), ("THREAD_LOCKED", THREAD_LOCKED), ("TWO_FA_ALREADY_ENABLED", TWO_FA_ALREADY_ENABLED), ("TWO_FACTOR_REQUIRED", TWO_FACTOR_REQUIRED), ("UNAUTHORIZED", UNAUTHORIZED), ("UNCLAIMED_ACCOUNT_CANNOT_ACCEPT_FRIEND_REQUESTS", UNCLAIMED_ACCOUNT_CANNOT_ACCEPT_FRIEND_REQUESTS), ("UNCLAIMED_ACCOUNT_CANNOT_ADD_REACTIONS", UNCLAIMED_ACCOUNT_CANNOT_ADD_REACTIONS), ("UNCLAIMED_ACCOUNT_CANNOT_VOTE", UNCLAIMED_ACCOUNT_CANNOT_VOTE), ("UNCLAIMED_ACCOUNT_CANNOT_CREATE_APPLICATIONS", UNCLAIMED_ACCOUNT_CANNOT_CREATE_APPLICATIONS), ("UNCLAIMED_ACCOUNT_CANNOT_CREATE_GUILDS", UNCLAIMED_ACCOUNT_CANNOT_CREATE_GUILDS), ("UNCLAIMED_ACCOUNT_CANNOT_JOIN_GROUP_DMS", UNCLAIMED_ACCOUNT_CANNOT_JOIN_GROUP_DMS), ("UNCLAIMED_ACCOUNT_CANNOT_JOIN_ONE_ON_ONE_VOICE_CALLS", UNCLAIMED_ACCOUNT_CANNOT_JOIN_ONE_ON_ONE_VOICE_CALLS), ("UNCLAIMED_ACCOUNT_CANNOT_JOIN_VOICE_CHANNELS", UNCLAIMED_ACCOUNT_CANNOT_JOIN_VOICE_CHANNELS), ("UNCLAIMED_ACCOUNT_CANNOT_MAKE_PURCHASES", UNCLAIMED_ACCOUNT_CANNOT_MAKE_PURCHASES), ("UNCLAIMED_ACCOUNT_CANNOT_SEND_DIRECT_MESSAGES", UNCLAIMED_ACCOUNT_CANNOT_SEND_DIRECT_MESSAGES), ("UNCLAIMED_ACCOUNT_CANNOT_SEND_FRIEND_REQUESTS", UNCLAIMED_ACCOUNT_CANNOT_SEND_FRIEND_REQUESTS), ("UNCLAIMED_ACCOUNT_CANNOT_SEND_MESSAGES", UNCLAIMED_ACCOUNT_CANNOT_SEND_MESSAGES), ("UNCLAIMED_ACCOUNT_CANNOT_SUBMIT_REPORTS", UNCLAIMED_ACCOUNT_CANNOT_SUBMIT_REPORTS), ("UNKNOWN_BADGE", UNKNOWN_BADGE), ("UNKNOWN_BAN", UNKNOWN_BAN), ("UNKNOWN_CHANNEL", UNKNOWN_CHANNEL), ("UNKNOWN_CONNECTION_PROVIDER", UNKNOWN_CONNECTION_PROVIDER), ("UNKNOWN_EMOJI", UNKNOWN_EMOJI), ("UNKNOWN_ENFORCEMENT_DECISION", UNKNOWN_ENFORCEMENT_DECISION), ("UNKNOWN_FAVORITE_MEME", UNKNOWN_FAVORITE_MEME), ("UNKNOWN_FORUM_TAG", UNKNOWN_FORUM_TAG), ("UNKNOWN_GIFT_CODE", UNKNOWN_GIFT_CODE), ("UNKNOWN_GUILD", UNKNOWN_GUILD), ("UNKNOWN_HARVEST", UNKNOWN_HARVEST), ("UNKNOWN_INVITE", UNKNOWN_INVITE), ("UNKNOWN_MEMBER", UNKNOWN_MEMBER), ("UNKNOWN_MESSAGE", UNKNOWN_MESSAGE), ("UNKNOWN_POLL_ANSWER", UNKNOWN_POLL_ANSWER), ("UNKNOWN_ORIGIN_HANDOFF", UNKNOWN_ORIGIN_HANDOFF), ("UNKNOWN_PASSKEY_BRIDGE", UNKNOWN_PASSKEY_BRIDGE), ("UNKNOWN_PASSKEY_MIGRATION", UNKNOWN_PASSKEY_MIGRATION), ("UNKNOWN_REPORT", UNKNOWN_REPORT), ("UNKNOWN_ROLE", UNKNOWN_ROLE), ("UNKNOWN_STICKER", UNKNOWN_STICKER), ("UNKNOWN_THREAD_MEMBER", UNKNOWN_THREAD_MEMBER), ("UNKNOWN_USER_FLAG", UNKNOWN_USER_FLAG), ("UNKNOWN_USER", UNKNOWN_USER), ("UNKNOWN_VOICE_REGION", UNKNOWN_VOICE_REGION), ("UNKNOWN_VOICE_SERVER", UNKNOWN_VOICE_SERVER), ("UNKNOWN_WEBAUTHN_CREDENTIAL", UNKNOWN_WEBAUTHN_CREDENTIAL), ("UNKNOWN_APPLICATION", UNKNOWN_APPLICATION), ("UNKNOWN_WEBHOOK", UNKNOWN_WEBHOOK), ("WEBHOOK_FORUM_TARGET_CONFLICT", WEBHOOK_FORUM_TARGET_CONFLICT), ("WEBHOOK_FORUM_TARGET_REQUIRED", WEBHOOK_FORUM_TARGET_REQUIRED), ("WEBHOOK_SERVICE_FORUM_UNSUPPORTED", WEBHOOK_SERVICE_FORUM_UNSUPPORTED), ("WEBHOOK_THREAD_NAME_REQUIRES_FORUM", WEBHOOK_THREAD_NAME_REQUIRES_FORUM), ("USERNAME_NOT_AVAILABLE", USERNAME_NOT_AVAILABLE), ("USERNAME_SIGN_IN_ONLY", USERNAME_SIGN_IN_ONLY), ("UPDATE_FAILED", UPDATE_FAILED), ("USER_BANNED_FROM_GUILD", USER_BANNED_FROM_GUILD), ("USER_IP_BANNED_FROM_GUILD", USER_IP_BANNED_FROM_GUILD), ("USER_NOT_IN_VOICE", USER_NOT_IN_VOICE), ("USER_OWNS_GUILDS", USER_OWNS_GUILDS), ("VALIDATION_ERROR", VALIDATION_ERROR), ("VOICE_CHANNEL_FULL", VOICE_CHANNEL_FULL), ("VOICE_JOIN_ENDPOINT_INVALID", VOICE_JOIN_ENDPOINT_INVALID), ("VOICE_JOIN_ENDPOINT_UNREACHABLE", VOICE_JOIN_ENDPOINT_UNREACHABLE), ("VOICE_JOIN_KEY_MISMATCH", VOICE_JOIN_KEY_MISMATCH), ("VOICE_JOIN_TOKEN_BUSY", VOICE_JOIN_TOKEN_BUSY), ("VOICE_JOIN_TOKEN_INVALID", VOICE_JOIN_TOKEN_INVALID), ("VOICE_NODE_SIGNATURE_INVALID", VOICE_NODE_SIGNATURE_INVALID), ("VOICE_NODE_TOKEN_EXPIRED", VOICE_NODE_TOKEN_EXPIRED), ("VOICE_NODE_UNKNOWN", VOICE_NODE_UNKNOWN), ("VOICE_SERVER_API_KEY_IN_USE", VOICE_SERVER_API_KEY_IN_USE), ("VOICE_SERVER_ID_IN_USE", VOICE_SERVER_ID_IN_USE), ("WEBAUTHN_CREDENTIAL_LIMIT_REACHED", WEBAUTHN_CREDENTIAL_LIMIT_REACHED), ("ACCOUNT_VERIFICATION_REQUIRED", ACCOUNT_VERIFICATION_REQUIRED), ("DATE_OF_BIRTH_REQUIRED", DATE_OF_BIRTH_REQUIRED), ("DATE_OF_BIRTH_ALREADY_SET", DATE_OF_BIRTH_ALREADY_SET), ("ACCOUNT_BELOW_MINIMUM_AGE", ACCOUNT_BELOW_MINIMUM_AGE), ("UNKNOWN_SIGN_IN_TICKET", UNKNOWN_SIGN_IN_TICKET), ("INVALID_SIGN_IN_CODE", INVALID_SIGN_IN_CODE), ("SIGN_IN_CODE_EXPIRED", SIGN_IN_CODE_EXPIRED), ("EMAIL_CODE_RESEND_COOLDOWN", EMAIL_CODE_RESEND_COOLDOWN), ("EMAIL_CODES_UNAVAILABLE", EMAIL_CODES_UNAVAILABLE), ("PASSWORD_SIGN_IN_REQUIRED", PASSWORD_SIGN_IN_REQUIRED), ("SUDO_SECOND_FACTOR_REQUIRED", SUDO_SECOND_FACTOR_REQUIRED), ("INSTANT_ACCOUNTS_DISABLED", INSTANT_ACCOUNTS_DISABLED), ("UNKNOWN_ACCOUNT_HANDOFF", UNKNOWN_ACCOUNT_HANDOFF), ("INVALID_ACCOUNT_HANDOFF_NONCE", INVALID_ACCOUNT_HANDOFF_NONCE), ("ACCOUNT_ALREADY_CLAIMED", ACCOUNT_ALREADY_CLAIMED), ("USE_CLAIM_ROUTE", USE_CLAIM_ROUTE), ("PASSWORD_REQUIRED_TO_CLAIM", PASSWORD_REQUIRED_TO_CLAIM), ("GUILD_VISITS_DISABLED", GUILD_VISITS_DISABLED), ("GUILD_VISIT_AGE_RESTRICTED", GUILD_VISIT_AGE_RESTRICTED), ("GUILD_VISIT_NOT_FOUND", GUILD_VISIT_NOT_FOUND), ("CHANNEL_MUST_BE_STAGE", CHANNEL_MUST_BE_STAGE), ("STAGE_ALREADY_OPEN", STAGE_ALREADY_OPEN), ("UNKNOWN_STAGE_INSTANCE", UNKNOWN_STAGE_INSTANCE), ("UNKNOWN_VOICE_STATE", UNKNOWN_VOICE_STATE), ("USER_NOT_IN_STAGE", USER_NOT_IN_STAGE), ("STAGE_SPEAKERS_FULL", STAGE_SPEAKERS_FULL), ("STAGE_REQUEST_QUEUE_FULL", STAGE_REQUEST_QUEUE_FULL), ("STAGE_FULL", STAGE_FULL), ("STAGE_PRIVACY_LEVEL_UNSUPPORTED", STAGE_PRIVACY_LEVEL_UNSUPPORTED), ("UNKNOWN_GUILD_SCHEDULED_EVENT", UNKNOWN_GUILD_SCHEDULED_EVENT), ("REQUEST_TO_SPEAK_TIMESTAMP_INVALID", REQUEST_TO_SPEAK_TIMESTAMP_INVALID), ("CANNOT_CHANGE_CHANNEL_TYPE", CANNOT_CHANGE_CHANNEL_TYPE), ("STAGE_CHANNELS_UNAVAILABLE", STAGE_CHANNELS_UNAVAILABLE), ("SELF_ASSIGNABLE_ROLES_UNAVAILABLE", SELF_ASSIGNABLE_ROLES_UNAVAILABLE), ("STAGE_CLIENT_UNSUPPORTED", STAGE_CLIENT_UNSUPPORTED), ("STAGE_UNAVAILABLE", STAGE_UNAVAILABLE)];
    }
}

/// `packages/constants/src/AppConstants.ts`
pub mod app_constants {
    pub const API_CODE_VERSION: u32 = 1;
    pub const DEFAULT_ACCENT_COLOR: &str = "#4641D9";
    pub const DEFAULT_API_VERSION: u32 = 1;
    pub const FAVORITES_GUILD_ID: &str = "@favorites";
    pub const FLUXERBOT_ID: &str = "0";
    pub const ME: &str = "@me";
}

/// `packages/constants/src/AuditLogActionType.ts`
pub mod audit_log_action_type {
    pub mod audit_log_action_type {
        pub const GUILD_UPDATE: u32 = 1;
        pub const CHANNEL_CREATE: u32 = 10;
        pub const CHANNEL_UPDATE: u32 = 11;
        pub const CHANNEL_DELETE: u32 = 12;
        pub const CHANNEL_OVERWRITE_CREATE: u32 = 13;
        pub const CHANNEL_OVERWRITE_UPDATE: u32 = 14;
        pub const CHANNEL_OVERWRITE_DELETE: u32 = 15;
        pub const MEMBER_KICK: u32 = 20;
        pub const MEMBER_PRUNE: u32 = 21;
        pub const MEMBER_BAN_ADD: u32 = 22;
        pub const MEMBER_BAN_REMOVE: u32 = 23;
        pub const MEMBER_UPDATE: u32 = 24;
        pub const MEMBER_ROLE_UPDATE: u32 = 25;
        pub const MEMBER_MOVE: u32 = 26;
        pub const MEMBER_DISCONNECT: u32 = 27;
        pub const BOT_ADD: u32 = 28;
        pub const ROLE_CREATE: u32 = 30;
        pub const ROLE_UPDATE: u32 = 31;
        pub const ROLE_DELETE: u32 = 32;
        pub const INVITE_CREATE: u32 = 40;
        pub const INVITE_UPDATE: u32 = 41;
        pub const INVITE_DELETE: u32 = 42;
        pub const WEBHOOK_CREATE: u32 = 50;
        pub const WEBHOOK_UPDATE: u32 = 51;
        pub const WEBHOOK_DELETE: u32 = 52;
        pub const EMOJI_CREATE: u32 = 60;
        pub const EMOJI_UPDATE: u32 = 61;
        pub const EMOJI_DELETE: u32 = 62;
        pub const STICKER_CREATE: u32 = 90;
        pub const STICKER_UPDATE: u32 = 91;
        pub const STICKER_DELETE: u32 = 92;
        pub const MESSAGE_DELETE: u32 = 72;
        pub const MESSAGE_BULK_DELETE: u32 = 73;
        pub const MESSAGE_PIN: u32 = 74;
        pub const MESSAGE_UNPIN: u32 = 75;
        pub const STAGE_INSTANCE_CREATE: u32 = 83;
        pub const STAGE_INSTANCE_UPDATE: u32 = 84;
        pub const STAGE_INSTANCE_DELETE: u32 = 85;
        pub const THREAD_CREATE: u32 = 110;
        pub const THREAD_UPDATE: u32 = 111;
        pub const THREAD_DELETE: u32 = 112;
        pub const ENTRIES: &[(&str, u32)] = &[("GUILD_UPDATE", GUILD_UPDATE), ("CHANNEL_CREATE", CHANNEL_CREATE), ("CHANNEL_UPDATE", CHANNEL_UPDATE), ("CHANNEL_DELETE", CHANNEL_DELETE), ("CHANNEL_OVERWRITE_CREATE", CHANNEL_OVERWRITE_CREATE), ("CHANNEL_OVERWRITE_UPDATE", CHANNEL_OVERWRITE_UPDATE), ("CHANNEL_OVERWRITE_DELETE", CHANNEL_OVERWRITE_DELETE), ("MEMBER_KICK", MEMBER_KICK), ("MEMBER_PRUNE", MEMBER_PRUNE), ("MEMBER_BAN_ADD", MEMBER_BAN_ADD), ("MEMBER_BAN_REMOVE", MEMBER_BAN_REMOVE), ("MEMBER_UPDATE", MEMBER_UPDATE), ("MEMBER_ROLE_UPDATE", MEMBER_ROLE_UPDATE), ("MEMBER_MOVE", MEMBER_MOVE), ("MEMBER_DISCONNECT", MEMBER_DISCONNECT), ("BOT_ADD", BOT_ADD), ("ROLE_CREATE", ROLE_CREATE), ("ROLE_UPDATE", ROLE_UPDATE), ("ROLE_DELETE", ROLE_DELETE), ("INVITE_CREATE", INVITE_CREATE), ("INVITE_UPDATE", INVITE_UPDATE), ("INVITE_DELETE", INVITE_DELETE), ("WEBHOOK_CREATE", WEBHOOK_CREATE), ("WEBHOOK_UPDATE", WEBHOOK_UPDATE), ("WEBHOOK_DELETE", WEBHOOK_DELETE), ("EMOJI_CREATE", EMOJI_CREATE), ("EMOJI_UPDATE", EMOJI_UPDATE), ("EMOJI_DELETE", EMOJI_DELETE), ("STICKER_CREATE", STICKER_CREATE), ("STICKER_UPDATE", STICKER_UPDATE), ("STICKER_DELETE", STICKER_DELETE), ("MESSAGE_DELETE", MESSAGE_DELETE), ("MESSAGE_BULK_DELETE", MESSAGE_BULK_DELETE), ("MESSAGE_PIN", MESSAGE_PIN), ("MESSAGE_UNPIN", MESSAGE_UNPIN), ("STAGE_INSTANCE_CREATE", STAGE_INSTANCE_CREATE), ("STAGE_INSTANCE_UPDATE", STAGE_INSTANCE_UPDATE), ("STAGE_INSTANCE_DELETE", STAGE_INSTANCE_DELETE), ("THREAD_CREATE", THREAD_CREATE), ("THREAD_UPDATE", THREAD_UPDATE), ("THREAD_DELETE", THREAD_DELETE)];
    }
}

/// `packages/constants/src/BadgeConstants.ts`
pub mod badge_constants {
    pub const BUILT_IN_BADGE_KINDS: &[&str] = &["staff", "premium", "guild_verified", "guild_partnered", "guild_discoverable"];
    pub const BUILT_IN_GUILD_BADGE_KINDS: &[&str] = &["verified", "partnered", "discoverable"];
    pub const CUSTOM_BADGES_PER_GUILD_CEILING: u32 = 200;
    pub const CUSTOM_BADGES_PER_USER_CEILING: u32 = 1000;
    pub const CUSTOM_BADGE_DESCRIPTION_MAX_LENGTH: u32 = 256;
    pub const CUSTOM_BADGE_LOOKUP_IDS_MAX: u32 = 100;
    pub const CUSTOM_BADGE_NAME_MAX_LENGTH: u32 = 64;
    pub const CUSTOM_BADGE_PAGE_LIMIT_DEFAULT: u32 = 100;
    pub const CUSTOM_BADGE_PAGE_LIMIT_MAX: u32 = 200;
    pub const CUSTOM_BADGE_REORDER_IDS_MAX: u32 = 1000;
    pub mod custom_badge_types {
        pub const USER: &str = "user";
        pub const GUILD: &str = "guild";
        pub const ENTRIES: &[(&str, &str)] = &[("USER", USER), ("GUILD", GUILD)];
    }
    pub const DEFAULT_CUSTOM_BADGES_PER_GUILD: u32 = 50;
    pub const DEFAULT_CUSTOM_BADGES_PER_USER: u32 = 100;
    pub const DISCOVERY_GUILD_BADGE_LIMIT: u32 = 100;
    pub const HIDEABLE_BUILT_IN_BADGE_KINDS: &[&str] = &["guild_verified", "guild_partnered", "guild_discoverable"];
    pub const MAX_HIDDEN_PROFILE_BADGES: u32 = 1008;
    pub const PREMIUM_PROFILE_BADGE_KINDS: &[&str] = &["plutonium", "visionary", "premium"];
}

/// `packages/constants/src/BotConstants.ts`
pub mod bot_constants {
    pub mod bot_flags {
        pub const FRIENDLY_BOT: u32 = 16;
        pub const FRIENDLY_BOT_MANUAL_APPROVAL: u32 = 32;
        pub const ENTRIES: &[(&str, u32)] = &[("FRIENDLY_BOT", FRIENDLY_BOT), ("FRIENDLY_BOT_MANUAL_APPROVAL", FRIENDLY_BOT_MANUAL_APPROVAL)];
    }
    pub mod bot_flags_descriptions {
        pub const FRIENDLY_BOT: &str = "Bot accepts friend requests from users";
        pub const FRIENDLY_BOT_MANUAL_APPROVAL: &str = "Bot requires manual approval for friend requests";
        pub const ENTRIES: &[(&str, &str)] = &[("FRIENDLY_BOT", FRIENDLY_BOT), ("FRIENDLY_BOT_MANUAL_APPROVAL", FRIENDLY_BOT_MANUAL_APPROVAL)];
    }
}

/// `packages/constants/src/CaptchaConstants.ts`
pub mod captcha_constants {
    pub mod captcha_providers {
        pub const NONE: &str = "none";
        pub const ALTCHA: &str = "altcha";
        pub const ENTRIES: &[(&str, &str)] = &[("NONE", NONE), ("ALTCHA", ALTCHA)];
    }
}

/// `packages/constants/src/ChannelConstants.ts`
pub mod channel_constants {
    pub const ALL_PERMISSIONS: u64 = 142436377701122047;
    pub const ANNOUNCEMENT_CONVERTIBLE_CHANNEL_TYPES: &[u32] = &[0, 5];
    pub const AUTOMATIC_VOICE_REGION_ID: &str = "automatic";
    pub mod allowed_mention_parse_types {
        pub const USERS: &str = "users";
        pub const ROLES: &str = "roles";
        pub const EVERYONE: &str = "everyone";
        pub const ENTRIES: &[(&str, &str)] = &[("USERS", USERS), ("ROLES", ROLES), ("EVERYONE", EVERYONE)];
    }
    pub mod allowed_mention_parse_types_descriptions {
        pub const USERS: &str = "Parse user mentions from the message content";
        pub const ROLES: &str = "Parse role mentions from the message content";
        pub const EVERYONE: &str = "Parse @everyone and @here mentions from the message content";
        pub const ENTRIES: &[(&str, &str)] = &[("USERS", USERS), ("ROLES", ROLES), ("EVERYONE", EVERYONE)];
    }
    pub const CHANNEL_FOLLOW_TARGET_TYPES: &[u32] = &[0];
    pub const CHANNEL_REINDEX_AFTER_TIMESTAMP: u32 = 1779557400;
    pub mod channel_overwrite_types {
        pub const ROLE: u32 = 0;
        pub const MEMBER: u32 = 1;
        pub const ENTRIES: &[(&str, u32)] = &[("ROLE", ROLE), ("MEMBER", MEMBER)];
    }
    pub mod channel_overwrite_types_descriptions {
        pub const ROLE: &str = "Overwrite applies to a role";
        pub const MEMBER: &str = "Overwrite applies to a member";
        pub const ENTRIES: &[(&str, &str)] = &[("ROLE", ROLE), ("MEMBER", MEMBER)];
    }
    pub mod channel_types {
        pub const GUILD_TEXT: u32 = 0;
        pub const DM: u32 = 1;
        pub const GUILD_VOICE: u32 = 2;
        pub const GROUP_DM: u32 = 3;
        pub const GUILD_CATEGORY: u32 = 4;
        pub const GUILD_ANNOUNCEMENT: u32 = 5;
        pub const ANNOUNCEMENT_THREAD: u32 = 10;
        pub const PUBLIC_THREAD: u32 = 11;
        pub const PRIVATE_THREAD: u32 = 12;
        pub const GUILD_STAGE_VOICE: u32 = 13;
        pub const GUILD_FORUM: u32 = 15;
        pub const GUILD_MEDIA: u32 = 16;
        pub const GUILD_LINK: u32 = 998;
        pub const DM_PERSONAL_NOTES: u32 = 999;
        pub const ENTRIES: &[(&str, u32)] = &[("GUILD_TEXT", GUILD_TEXT), ("DM", DM), ("GUILD_VOICE", GUILD_VOICE), ("GROUP_DM", GROUP_DM), ("GUILD_CATEGORY", GUILD_CATEGORY), ("GUILD_ANNOUNCEMENT", GUILD_ANNOUNCEMENT), ("ANNOUNCEMENT_THREAD", ANNOUNCEMENT_THREAD), ("PUBLIC_THREAD", PUBLIC_THREAD), ("PRIVATE_THREAD", PRIVATE_THREAD), ("GUILD_STAGE_VOICE", GUILD_STAGE_VOICE), ("GUILD_FORUM", GUILD_FORUM), ("GUILD_MEDIA", GUILD_MEDIA), ("GUILD_LINK", GUILD_LINK), ("DM_PERSONAL_NOTES", DM_PERSONAL_NOTES)];
    }
    pub const DEFAULT_PERMISSIONS: u64 = 18577490301013569;
    pub const ELEVATED_PERMISSIONS: u64 = 72058695428612158;
    pub mod embed_media_flags {
        pub const CONTAINS_EXPLICIT_MEDIA: u32 = 16;
        pub const IS_ANIMATED: u32 = 32;
        pub const ENTRIES: &[(&str, u32)] = &[("CONTAINS_EXPLICIT_MEDIA", CONTAINS_EXPLICIT_MEDIA), ("IS_ANIMATED", IS_ANIMATED)];
    }
    pub mod embed_media_flags_descriptions {
        pub const CONTAINS_EXPLICIT_MEDIA: &str = "Embed media contains explicit content";
        pub const IS_ANIMATED: &str = "Embed media is animated";
        pub const ENTRIES: &[(&str, &str)] = &[("CONTAINS_EXPLICIT_MEDIA", CONTAINS_EXPLICIT_MEDIA), ("IS_ANIMATED", IS_ANIMATED)];
    }
    pub const GUILD_TEXT_BASED_CHANNEL_TYPES: &[u32] = &[0, 2, 5, 13];
    pub mod invite_types {
        pub const GUILD: u32 = 0;
        pub const GROUP_DM: u32 = 1;
        pub const ENTRIES: &[(&str, u32)] = &[("GUILD", GUILD), ("GROUP_DM", GROUP_DM)];
    }
    pub mod message_attachment_flags {
        pub const IS_SPOILER: u32 = 8;
        pub const CONTAINS_EXPLICIT_MEDIA: u32 = 16;
        pub const IS_ANIMATED: u32 = 32;
        pub const ENTRIES: &[(&str, u32)] = &[("IS_SPOILER", IS_SPOILER), ("CONTAINS_EXPLICIT_MEDIA", CONTAINS_EXPLICIT_MEDIA), ("IS_ANIMATED", IS_ANIMATED)];
    }
    pub mod message_attachment_flags_descriptions {
        pub const IS_SPOILER: &str = "Attachment is marked as a spoiler";
        pub const CONTAINS_EXPLICIT_MEDIA: &str = "Attachment contains explicit media content";
        pub const IS_ANIMATED: &str = "Attachment is animated";
        pub const ENTRIES: &[(&str, &str)] = &[("IS_SPOILER", IS_SPOILER), ("CONTAINS_EXPLICIT_MEDIA", CONTAINS_EXPLICIT_MEDIA), ("IS_ANIMATED", IS_ANIMATED)];
    }
    pub mod message_embed_types {
        pub const RICH: &str = "rich";
        pub const ARTICLE: &str = "article";
        pub const LINK: &str = "link";
        pub const IMAGE: &str = "image";
        pub const VIDEO: &str = "video";
        pub const AUDIO: &str = "audio";
        pub const GIFV: &str = "gifv";
        pub const BLUESKY: &str = "bluesky";
        pub const ENTRIES: &[(&str, &str)] = &[("RICH", RICH), ("ARTICLE", ARTICLE), ("LINK", LINK), ("IMAGE", IMAGE), ("VIDEO", VIDEO), ("AUDIO", AUDIO), ("GIFV", GIFV), ("BLUESKY", BLUESKY)];
    }
    pub mod message_flags {
        pub const CROSSPOSTED: u32 = 1;
        pub const IS_CROSSPOST: u32 = 2;
        pub const SUPPRESS_EMBEDS: u32 = 4;
        pub const SOURCE_MESSAGE_DELETED: u32 = 8;
        pub const SUPPRESS_NOTIFICATIONS: u32 = 4096;
        pub const VOICE_MESSAGE: u32 = 8192;
        pub const STAGE_ENDED_AUTOMATICALLY: u32 = 16777216;
        pub const ENTRIES: &[(&str, u32)] = &[("CROSSPOSTED", CROSSPOSTED), ("IS_CROSSPOST", IS_CROSSPOST), ("SUPPRESS_EMBEDS", SUPPRESS_EMBEDS), ("SOURCE_MESSAGE_DELETED", SOURCE_MESSAGE_DELETED), ("SUPPRESS_NOTIFICATIONS", SUPPRESS_NOTIFICATIONS), ("VOICE_MESSAGE", VOICE_MESSAGE), ("STAGE_ENDED_AUTOMATICALLY", STAGE_ENDED_AUTOMATICALLY)];
    }
    pub mod message_flags_descriptions {
        pub const CROSSPOSTED: &str = "This message has been published to channels that follow this announcement channel";
        pub const IS_CROSSPOST: &str = "This message was delivered from an announcement channel this channel follows";
        pub const SUPPRESS_EMBEDS: &str = "Do not include embeds when serialising this message";
        pub const SOURCE_MESSAGE_DELETED: &str = "The published message this copy came from has been deleted";
        pub const SUPPRESS_NOTIFICATIONS: &str = "This message will not trigger push or desktop notifications";
        pub const VOICE_MESSAGE: &str = "This message is a voice message";
        pub const STAGE_ENDED_AUTOMATICALLY: &str = "This stage end message is for a stage that ended on its own";
        pub const ENTRIES: &[(&str, &str)] = &[("CROSSPOSTED", CROSSPOSTED), ("IS_CROSSPOST", IS_CROSSPOST), ("SUPPRESS_EMBEDS", SUPPRESS_EMBEDS), ("SOURCE_MESSAGE_DELETED", SOURCE_MESSAGE_DELETED), ("SUPPRESS_NOTIFICATIONS", SUPPRESS_NOTIFICATIONS), ("VOICE_MESSAGE", VOICE_MESSAGE), ("STAGE_ENDED_AUTOMATICALLY", STAGE_ENDED_AUTOMATICALLY)];
    }
    pub mod message_preview_context {
        pub const SETTINGS: &str = "SETTINGS";
        pub const LIST_POPOUT: &str = "LIST_POPOUT";
        pub const ENTRIES: &[(&str, &str)] = &[("SETTINGS", SETTINGS), ("LIST_POPOUT", LIST_POPOUT)];
    }
    pub mod message_reference_types {
        pub const DEFAULT: u32 = 0;
        pub const FORWARD: u32 = 1;
        pub const ENTRIES: &[(&str, u32)] = &[("DEFAULT", DEFAULT), ("FORWARD", FORWARD)];
    }
    pub mod message_reference_types_descriptions {
        pub const DEFAULT: &str = "Default reference (reply)";
        pub const FORWARD: &str = "Forwarded message reference";
        pub const ENTRIES: &[(&str, &str)] = &[("DEFAULT", DEFAULT), ("FORWARD", FORWARD)];
    }
    pub mod message_states {
        pub const SENT: &str = "SENT";
        pub const SENDING: &str = "SENDING";
        pub const EDITING: &str = "EDITING";
        pub const FAILED: &str = "FAILED";
        pub const ENTRIES: &[(&str, &str)] = &[("SENT", SENT), ("SENDING", SENDING), ("EDITING", EDITING), ("FAILED", FAILED)];
    }
    pub mod message_types {
        pub const DEFAULT: u32 = 0;
        pub const RECIPIENT_ADD: u32 = 1;
        pub const RECIPIENT_REMOVE: u32 = 2;
        pub const CALL: u32 = 3;
        pub const CHANNEL_NAME_CHANGE: u32 = 4;
        pub const CHANNEL_ICON_CHANGE: u32 = 5;
        pub const CHANNEL_PINNED_MESSAGE: u32 = 6;
        pub const USER_JOIN: u32 = 7;
        pub const CHANNEL_FOLLOW_ADD: u32 = 12;
        pub const THREAD_CREATED: u32 = 18;
        pub const REPLY: u32 = 19;
        pub const THREAD_STARTER_MESSAGE: u32 = 21;
        pub const STAGE_START: u32 = 27;
        pub const STAGE_END: u32 = 28;
        pub const STAGE_SPEAKER: u32 = 29;
        pub const STAGE_RAISE_HAND: u32 = 30;
        pub const STAGE_TOPIC: u32 = 31;
        pub const POLL_RESULT: u32 = 46;
        pub const CLIENT_SYSTEM: u32 = 99;
        pub const ENTRIES: &[(&str, u32)] = &[("DEFAULT", DEFAULT), ("RECIPIENT_ADD", RECIPIENT_ADD), ("RECIPIENT_REMOVE", RECIPIENT_REMOVE), ("CALL", CALL), ("CHANNEL_NAME_CHANGE", CHANNEL_NAME_CHANGE), ("CHANNEL_ICON_CHANGE", CHANNEL_ICON_CHANGE), ("CHANNEL_PINNED_MESSAGE", CHANNEL_PINNED_MESSAGE), ("USER_JOIN", USER_JOIN), ("CHANNEL_FOLLOW_ADD", CHANNEL_FOLLOW_ADD), ("THREAD_CREATED", THREAD_CREATED), ("REPLY", REPLY), ("THREAD_STARTER_MESSAGE", THREAD_STARTER_MESSAGE), ("STAGE_START", STAGE_START), ("STAGE_END", STAGE_END), ("STAGE_SPEAKER", STAGE_SPEAKER), ("STAGE_RAISE_HAND", STAGE_RAISE_HAND), ("STAGE_TOPIC", STAGE_TOPIC), ("POLL_RESULT", POLL_RESULT), ("CLIENT_SYSTEM", CLIENT_SYSTEM)];
    }
    pub mod permissions {
        pub const CREATE_INSTANT_INVITE: u64 = 1;
        pub const KICK_MEMBERS: u64 = 2;
        pub const BAN_MEMBERS: u64 = 4;
        pub const ADMINISTRATOR: u64 = 8;
        pub const MANAGE_CHANNELS: u64 = 16;
        pub const MANAGE_GUILD: u64 = 32;
        pub const ADD_REACTIONS: u64 = 64;
        pub const VIEW_AUDIT_LOG: u64 = 128;
        pub const PRIORITY_SPEAKER: u64 = 256;
        pub const STREAM: u64 = 512;
        pub const VIEW_CHANNEL: u64 = 1024;
        pub const SEND_MESSAGES: u64 = 2048;
        pub const SEND_TTS_MESSAGES: u64 = 4096;
        pub const MANAGE_MESSAGES: u64 = 8192;
        pub const EMBED_LINKS: u64 = 16384;
        pub const ATTACH_FILES: u64 = 32768;
        pub const READ_MESSAGE_HISTORY: u64 = 65536;
        pub const MENTION_EVERYONE: u64 = 131072;
        pub const USE_EXTERNAL_EMOJIS: u64 = 262144;
        pub const CONNECT: u64 = 1048576;
        pub const SPEAK: u64 = 2097152;
        pub const MUTE_MEMBERS: u64 = 4194304;
        pub const DEAFEN_MEMBERS: u64 = 8388608;
        pub const MOVE_MEMBERS: u64 = 16777216;
        pub const USE_VAD: u64 = 33554432;
        pub const CHANGE_NICKNAME: u64 = 67108864;
        pub const MANAGE_NICKNAMES: u64 = 134217728;
        pub const MANAGE_ROLES: u64 = 268435456;
        pub const MANAGE_WEBHOOKS: u64 = 536870912;
        pub const MANAGE_EXPRESSIONS: u64 = 1073741824;
        pub const REQUEST_TO_SPEAK: u64 = 4294967296;
        pub const USE_EXTERNAL_STICKERS: u64 = 137438953472;
        pub const MODERATE_MEMBERS: u64 = 1099511627776;
        pub const CREATE_EXPRESSIONS: u64 = 8796093022208;
        pub const SEND_POLLS: u64 = 562949953421312;
        pub const PIN_MESSAGES: u64 = 2251799813685248;
        pub const BYPASS_SLOWMODE: u64 = 4503599627370496;
        pub const UPDATE_RTC_REGION: u64 = 9007199254740992;
        pub const VIEW_CHANNEL_MEMBERS: u64 = 18014398509481984;
        pub const MODERATE_STAGE: u64 = 36028797018963968;
        pub const SEE_VOTES_ON_ANONYMOUS_POLLS: u64 = 72057594037927936;
        pub const ENTRIES: &[(&str, u64)] = &[("CREATE_INSTANT_INVITE", CREATE_INSTANT_INVITE), ("KICK_MEMBERS", KICK_MEMBERS), ("BAN_MEMBERS", BAN_MEMBERS), ("ADMINISTRATOR", ADMINISTRATOR), ("MANAGE_CHANNELS", MANAGE_CHANNELS), ("MANAGE_GUILD", MANAGE_GUILD), ("ADD_REACTIONS", ADD_REACTIONS), ("VIEW_AUDIT_LOG", VIEW_AUDIT_LOG), ("PRIORITY_SPEAKER", PRIORITY_SPEAKER), ("STREAM", STREAM), ("VIEW_CHANNEL", VIEW_CHANNEL), ("SEND_MESSAGES", SEND_MESSAGES), ("SEND_TTS_MESSAGES", SEND_TTS_MESSAGES), ("MANAGE_MESSAGES", MANAGE_MESSAGES), ("EMBED_LINKS", EMBED_LINKS), ("ATTACH_FILES", ATTACH_FILES), ("READ_MESSAGE_HISTORY", READ_MESSAGE_HISTORY), ("MENTION_EVERYONE", MENTION_EVERYONE), ("USE_EXTERNAL_EMOJIS", USE_EXTERNAL_EMOJIS), ("CONNECT", CONNECT), ("SPEAK", SPEAK), ("MUTE_MEMBERS", MUTE_MEMBERS), ("DEAFEN_MEMBERS", DEAFEN_MEMBERS), ("MOVE_MEMBERS", MOVE_MEMBERS), ("USE_VAD", USE_VAD), ("CHANGE_NICKNAME", CHANGE_NICKNAME), ("MANAGE_NICKNAMES", MANAGE_NICKNAMES), ("MANAGE_ROLES", MANAGE_ROLES), ("MANAGE_WEBHOOKS", MANAGE_WEBHOOKS), ("MANAGE_EXPRESSIONS", MANAGE_EXPRESSIONS), ("REQUEST_TO_SPEAK", REQUEST_TO_SPEAK), ("USE_EXTERNAL_STICKERS", USE_EXTERNAL_STICKERS), ("MODERATE_MEMBERS", MODERATE_MEMBERS), ("CREATE_EXPRESSIONS", CREATE_EXPRESSIONS), ("SEND_POLLS", SEND_POLLS), ("PIN_MESSAGES", PIN_MESSAGES), ("BYPASS_SLOWMODE", BYPASS_SLOWMODE), ("UPDATE_RTC_REGION", UPDATE_RTC_REGION), ("VIEW_CHANNEL_MEMBERS", VIEW_CHANNEL_MEMBERS), ("MODERATE_STAGE", MODERATE_STAGE), ("SEE_VOTES_ON_ANONYMOUS_POLLS", SEE_VOTES_ON_ANONYMOUS_POLLS)];
    }
    pub mod permissions_descriptions {
        pub const CREATE_INSTANT_INVITE: &str = "Allows creation of instant invites";
        pub const KICK_MEMBERS: &str = "Allows kicking members from the guild";
        pub const BAN_MEMBERS: &str = "Allows banning members from the guild";
        pub const ADMINISTRATOR: &str = "Grants all permissions and bypasses channel permission overwrites";
        pub const MANAGE_CHANNELS: &str = "Allows management, editing, and deletion of channels";
        pub const MANAGE_GUILD: &str = "Allows management and editing of the guild";
        pub const ADD_REACTIONS: &str = "Allows adding reactions to messages";
        pub const VIEW_AUDIT_LOG: &str = "Allows viewing of the audit log";
        pub const PRIORITY_SPEAKER: &str = "Allows using priority speaker in a voice channel";
        pub const STREAM: &str = "Allows the user to go live";
        pub const VIEW_CHANNEL: &str = "Allows viewing a channel";
        pub const SEND_MESSAGES: &str = "Allows sending messages in a channel";
        pub const SEND_TTS_MESSAGES: &str = "Allows sending text-to-speech messages";
        pub const MANAGE_MESSAGES: &str = "Allows for deleting and pinning messages";
        pub const EMBED_LINKS: &str = "Links sent will have an embed automatically";
        pub const ATTACH_FILES: &str = "Allows uploading files";
        pub const READ_MESSAGE_HISTORY: &str = "Allows reading message history";
        pub const MENTION_EVERYONE: &str = "Allows using @everyone and @here mentions";
        pub const USE_EXTERNAL_EMOJIS: &str = "Allows using emojis from other guilds";
        pub const CONNECT: &str = "Allows connecting to a voice channel";
        pub const SPEAK: &str = "Allows speaking in a voice channel";
        pub const MUTE_MEMBERS: &str = "Allows muting members in voice channels";
        pub const DEAFEN_MEMBERS: &str = "Allows deafening members in voice channels";
        pub const MOVE_MEMBERS: &str = "Allows moving members between voice channels";
        pub const USE_VAD: &str = "Allows using voice activity detection";
        pub const CHANGE_NICKNAME: &str = "Allows changing own nickname";
        pub const MANAGE_NICKNAMES: &str = "Allows changing other members nicknames";
        pub const MANAGE_ROLES: &str = "Allows management and editing of roles";
        pub const MANAGE_WEBHOOKS: &str = "Allows management and editing of webhooks";
        pub const MANAGE_EXPRESSIONS: &str = "Allows management of guild expressions";
        pub const REQUEST_TO_SPEAK: &str = "Allows requesting to speak in stage channels";
        pub const USE_EXTERNAL_STICKERS: &str = "Allows using stickers from other guilds";
        pub const MODERATE_MEMBERS: &str = "Allows timing out users";
        pub const CREATE_EXPRESSIONS: &str = "Allows creating guild expressions";
        pub const SEND_POLLS: &str = "Allows sending polls";
        pub const PIN_MESSAGES: &str = "Allows pinning messages";
        pub const BYPASS_SLOWMODE: &str = "Allows bypassing slowmode";
        pub const UPDATE_RTC_REGION: &str = "Allows updating the voice region";
        pub const VIEW_CHANNEL_MEMBERS: &str = "Allows viewing the member list in a channel";
        pub const MODERATE_STAGE: &str = "Allows inviting speakers, moving speakers to the audience, and starting, editing and ending stages";
        pub const SEE_VOTES_ON_ANONYMOUS_POLLS: &str = "Allows seeing votes on anonymous polls";
        pub const ENTRIES: &[(&str, &str)] = &[("CREATE_INSTANT_INVITE", CREATE_INSTANT_INVITE), ("KICK_MEMBERS", KICK_MEMBERS), ("BAN_MEMBERS", BAN_MEMBERS), ("ADMINISTRATOR", ADMINISTRATOR), ("MANAGE_CHANNELS", MANAGE_CHANNELS), ("MANAGE_GUILD", MANAGE_GUILD), ("ADD_REACTIONS", ADD_REACTIONS), ("VIEW_AUDIT_LOG", VIEW_AUDIT_LOG), ("PRIORITY_SPEAKER", PRIORITY_SPEAKER), ("STREAM", STREAM), ("VIEW_CHANNEL", VIEW_CHANNEL), ("SEND_MESSAGES", SEND_MESSAGES), ("SEND_TTS_MESSAGES", SEND_TTS_MESSAGES), ("MANAGE_MESSAGES", MANAGE_MESSAGES), ("EMBED_LINKS", EMBED_LINKS), ("ATTACH_FILES", ATTACH_FILES), ("READ_MESSAGE_HISTORY", READ_MESSAGE_HISTORY), ("MENTION_EVERYONE", MENTION_EVERYONE), ("USE_EXTERNAL_EMOJIS", USE_EXTERNAL_EMOJIS), ("CONNECT", CONNECT), ("SPEAK", SPEAK), ("MUTE_MEMBERS", MUTE_MEMBERS), ("DEAFEN_MEMBERS", DEAFEN_MEMBERS), ("MOVE_MEMBERS", MOVE_MEMBERS), ("USE_VAD", USE_VAD), ("CHANGE_NICKNAME", CHANGE_NICKNAME), ("MANAGE_NICKNAMES", MANAGE_NICKNAMES), ("MANAGE_ROLES", MANAGE_ROLES), ("MANAGE_WEBHOOKS", MANAGE_WEBHOOKS), ("MANAGE_EXPRESSIONS", MANAGE_EXPRESSIONS), ("REQUEST_TO_SPEAK", REQUEST_TO_SPEAK), ("USE_EXTERNAL_STICKERS", USE_EXTERNAL_STICKERS), ("MODERATE_MEMBERS", MODERATE_MEMBERS), ("CREATE_EXPRESSIONS", CREATE_EXPRESSIONS), ("SEND_POLLS", SEND_POLLS), ("PIN_MESSAGES", PIN_MESSAGES), ("BYPASS_SLOWMODE", BYPASS_SLOWMODE), ("UPDATE_RTC_REGION", UPDATE_RTC_REGION), ("VIEW_CHANNEL_MEMBERS", VIEW_CHANNEL_MEMBERS), ("MODERATE_STAGE", MODERATE_STAGE), ("SEE_VOTES_ON_ANONYMOUS_POLLS", SEE_VOTES_ON_ANONYMOUS_POLLS)];
    }
    pub const SENDABLE_MESSAGE_FLAGS: u32 = 12292;
    pub const TEXT_BASED_CHANNEL_TYPES: &[u32] = &[0, 2, 5, 13, 1, 999, 3];
    pub mod webhook_types {
        pub const INCOMING: u32 = 1;
        pub const CHANNEL_FOLLOWER: u32 = 2;
        pub const ENTRIES: &[(&str, u32)] = &[("INCOMING", INCOMING), ("CHANNEL_FOLLOWER", CHANNEL_FOLLOWER)];
    }
}

/// `packages/constants/src/ConnectionConstants.ts`
pub mod connection_constants {
    pub const CONNECTION_INITIATION_TOKEN_EXPIRY_MS: u32 = 1800000;
    pub const CONNECTION_VERIFICATION_TOKEN_LENGTH: u32 = 32;
    pub mod connection_types {
        pub const BLUESKY: &str = "bsky";
        pub const DOMAIN: &str = "domain";
        pub const OAUTH: &str = "oauth";
        pub const ENTRIES: &[(&str, &str)] = &[("BLUESKY", BLUESKY), ("DOMAIN", DOMAIN), ("OAUTH", OAUTH)];
    }
    pub mod connection_visibility_flags {
        pub const EVERYONE: u32 = 1;
        pub const FRIENDS: u32 = 2;
        pub const MUTUAL_GUILDS: u32 = 4;
        pub const ENTRIES: &[(&str, u32)] = &[("EVERYONE", EVERYONE), ("FRIENDS", FRIENDS), ("MUTUAL_GUILDS", MUTUAL_GUILDS)];
    }
    pub mod connection_visibility_flags_descriptions {
        pub const EVERYONE: &str = "Allow anyone to see this connection";
        pub const FRIENDS: &str = "Allow friends to see this connection";
        pub const MUTUAL_GUILDS: &str = "Allow members from mutual guilds to see this connection";
        pub const ENTRIES: &[(&str, &str)] = &[("EVERYONE", EVERYONE), ("FRIENDS", FRIENDS), ("MUTUAL_GUILDS", MUTUAL_GUILDS)];
    }
    pub const MAX_CONNECTIONS_PER_USER: u32 = 20;
    pub const MAX_CONNECTION_PROVIDERS: u32 = 20;
}

/// `packages/constants/src/Core.ts`
pub mod core {
    pub const ADMIN_OAUTH2_APPLICATION_ID: u64 = 1234567890123456789;
    pub mod deletion_reasons {
        pub const USER_REQUESTED: u32 = 1;
        pub const OTHER: u32 = 2;
        pub const SPAM: u32 = 3;
        pub const CHEATING_OR_EXPLOITATION: u32 = 4;
        pub const COORDINATED_RAIDING: u32 = 5;
        pub const AUTOMATION_OR_SELFBOT: u32 = 6;
        pub const NONCONSENSUAL_SEXUAL_CONTENT: u32 = 7;
        pub const SCAM_OR_SOCIAL_ENGINEERING: u32 = 8;
        pub const CHILD_SEXUAL_CONTENT: u32 = 9;
        pub const PRIVACY_VIOLATION_OR_DOXXING: u32 = 10;
        pub const HARASSMENT_OR_BULLYING: u32 = 11;
        pub const PAYMENT_FRAUD: u32 = 12;
        pub const CHILD_SAFETY_VIOLATION: u32 = 13;
        pub const BILLING_DISPUTE_OR_ABUSE: u32 = 14;
        pub const UNSOLICITED_EXPLICIT_CONTENT: u32 = 15;
        pub const GRAPHIC_VIOLENCE: u32 = 16;
        pub const BAN_EVASION: u32 = 17;
        pub const TOKEN_OR_CREDENTIAL_SCAM: u32 = 18;
        pub const INACTIVITY: u32 = 19;
        pub const HATE_SPEECH_OR_EXTREMIST_CONTENT: u32 = 20;
        pub const MALICIOUS_LINKS_OR_MALWARE: u32 = 21;
        pub const IMPERSONATION_OR_FAKE_IDENTITY: u32 = 22;
        pub const THREATS_OR_VIOLENT_SPEECH: u32 = 23;
        pub const VIOLENT_EXTREMISM: u32 = 24;
        pub const SELF_HARM_PROMOTION: u32 = 25;
        pub const SEXUAL_CONTENT_PLACEMENT: u32 = 26;
        pub const ILLEGAL_GOODS_OR_ACTIVITY: u32 = 27;
        pub const HARMFUL_DECEPTION: u32 = 28;
        pub const REPORTING_ABUSE: u32 = 29;
        pub const UNDERAGE_ACCOUNT: u32 = 30;
        pub const COPYRIGHT: u32 = 31;
        pub const BELOW_MINIMUM_AGE: u32 = 32;
        pub const UNCLAIMED_ACCOUNT_ABANDONED: u32 = 33;
        pub const LEGACY_BILLING_DISPUTE: u32 = 34;
        pub const FICTIONAL_MINOR_SEXUAL_CONTENT: u32 = 35;
        pub const ENTRIES: &[(&str, u32)] = &[("USER_REQUESTED", USER_REQUESTED), ("OTHER", OTHER), ("SPAM", SPAM), ("CHEATING_OR_EXPLOITATION", CHEATING_OR_EXPLOITATION), ("COORDINATED_RAIDING", COORDINATED_RAIDING), ("AUTOMATION_OR_SELFBOT", AUTOMATION_OR_SELFBOT), ("NONCONSENSUAL_SEXUAL_CONTENT", NONCONSENSUAL_SEXUAL_CONTENT), ("SCAM_OR_SOCIAL_ENGINEERING", SCAM_OR_SOCIAL_ENGINEERING), ("CHILD_SEXUAL_CONTENT", CHILD_SEXUAL_CONTENT), ("PRIVACY_VIOLATION_OR_DOXXING", PRIVACY_VIOLATION_OR_DOXXING), ("HARASSMENT_OR_BULLYING", HARASSMENT_OR_BULLYING), ("PAYMENT_FRAUD", PAYMENT_FRAUD), ("CHILD_SAFETY_VIOLATION", CHILD_SAFETY_VIOLATION), ("BILLING_DISPUTE_OR_ABUSE", BILLING_DISPUTE_OR_ABUSE), ("UNSOLICITED_EXPLICIT_CONTENT", UNSOLICITED_EXPLICIT_CONTENT), ("GRAPHIC_VIOLENCE", GRAPHIC_VIOLENCE), ("BAN_EVASION", BAN_EVASION), ("TOKEN_OR_CREDENTIAL_SCAM", TOKEN_OR_CREDENTIAL_SCAM), ("INACTIVITY", INACTIVITY), ("HATE_SPEECH_OR_EXTREMIST_CONTENT", HATE_SPEECH_OR_EXTREMIST_CONTENT), ("MALICIOUS_LINKS_OR_MALWARE", MALICIOUS_LINKS_OR_MALWARE), ("IMPERSONATION_OR_FAKE_IDENTITY", IMPERSONATION_OR_FAKE_IDENTITY), ("THREATS_OR_VIOLENT_SPEECH", THREATS_OR_VIOLENT_SPEECH), ("VIOLENT_EXTREMISM", VIOLENT_EXTREMISM), ("SELF_HARM_PROMOTION", SELF_HARM_PROMOTION), ("SEXUAL_CONTENT_PLACEMENT", SEXUAL_CONTENT_PLACEMENT), ("ILLEGAL_GOODS_OR_ACTIVITY", ILLEGAL_GOODS_OR_ACTIVITY), ("HARMFUL_DECEPTION", HARMFUL_DECEPTION), ("REPORTING_ABUSE", REPORTING_ABUSE), ("UNDERAGE_ACCOUNT", UNDERAGE_ACCOUNT), ("COPYRIGHT", COPYRIGHT), ("BELOW_MINIMUM_AGE", BELOW_MINIMUM_AGE), ("UNCLAIMED_ACCOUNT_ABANDONED", UNCLAIMED_ACCOUNT_ABANDONED), ("LEGACY_BILLING_DISPUTE", LEGACY_BILLING_DISPUTE), ("FICTIONAL_MINOR_SEXUAL_CONTENT", FICTIONAL_MINOR_SEXUAL_CONTENT)];
    }
    pub const FLUXER_EPOCH: u64 = 1420070400000;
}

/// `packages/constants/src/DiscoveryConstants.ts`
pub mod discovery_constants {
    pub const DISCOVERY_DEFAULT_LANGUAGE: &str = "en-US";
    pub const DISCOVERY_DESCRIPTION_MAX_LENGTH: u32 = 300;
    pub const DISCOVERY_DESCRIPTION_MIN_LENGTH: u32 = 10;
    pub const DISCOVERY_MAX_TAGS: u32 = 10;
    pub const DISCOVERY_TAG_MAX_LENGTH: u32 = 30;
    pub const DISCOVERY_TAG_MIN_LENGTH: u32 = 2;
    pub mod discovery_application_status {
        pub const PENDING: &str = "pending";
        pub const APPROVED: &str = "approved";
        pub const REJECTED: &str = "rejected";
        pub const REMOVED: &str = "removed";
        pub const ENTRIES: &[(&str, &str)] = &[("PENDING", PENDING), ("APPROVED", APPROVED), ("REJECTED", REJECTED), ("REMOVED", REMOVED)];
    }
    pub mod discovery_categories {
        pub const GAMING: u32 = 0;
        pub const MUSIC: u32 = 1;
        pub const ENTERTAINMENT: u32 = 2;
        pub const EDUCATION: u32 = 3;
        pub const SCIENCE_AND_TECHNOLOGY: u32 = 4;
        pub const CONTENT_CREATOR: u32 = 5;
        pub const ANIME_AND_MANGA: u32 = 6;
        pub const MOVIES_AND_TV: u32 = 7;
        pub const OTHER: u32 = 8;
        pub const ENTRIES: &[(&str, u32)] = &[("GAMING", GAMING), ("MUSIC", MUSIC), ("ENTERTAINMENT", ENTERTAINMENT), ("EDUCATION", EDUCATION), ("SCIENCE_AND_TECHNOLOGY", SCIENCE_AND_TECHNOLOGY), ("CONTENT_CREATOR", CONTENT_CREATOR), ("ANIME_AND_MANGA", ANIME_AND_MANGA), ("MOVIES_AND_TV", MOVIES_AND_TV), ("OTHER", OTHER)];
    }
    pub mod discovery_category_labels {
        pub const _0: &str = "Gaming";
        pub const _1: &str = "Music";
        pub const _2: &str = "Entertainment";
        pub const _3: &str = "Education";
        pub const _4: &str = "Science & Technology";
        pub const _5: &str = "Streamers & Artists";
        pub const _6: &str = "Anime & Manga";
        pub const _7: &str = "Movies & TV";
        pub const _8: &str = "Other";
        pub const ENTRIES: &[(&str, &str)] = &[("0", _0), ("1", _1), ("2", _2), ("3", _3), ("4", _4), ("5", _5), ("6", _6), ("7", _7), ("8", _8)];
    }
}

/// `packages/constants/src/DiscriminatorConstants.ts`
pub mod discriminator_constants {
    pub const NON_SELF_HOSTED_RESERVED_DISCRIMINATORS: &[u32] = &[1, 2, 3, 4, 5, 6, 7, 8, 9, 67, 69, 404, 420, 666, 911, 1000, 1111, 1234, 1337, 2000, 2025, 2026, 2027, 2222, 2345, 3000, 3333, 3456, 4000, 4321, 4444, 4567, 5000, 5432, 5555, 5678, 6000, 6543, 6666, 6789, 6969, 7000, 7654, 7777, 7890, 8000, 8008, 8055, 8080, 8765, 8888, 9000, 9001, 9876, 9999];
}

/// `packages/constants/src/EmojiConstants.ts`
pub mod emoji_constants {
    pub const SKIN_TONE_SURROGATES: &[&str] = &["🏻", "🏼", "🏽", "🏾", "🏿"];
}

/// `packages/constants/src/EnforcementReasons.ts`
pub mod enforcement_reasons {
    pub const ACCOUNT_DELETION_MIN_DAYS: u32 = 14;
    pub const ENFORCEMENT_APPEAL_WINDOW_DAYS: u32 = 60;
    pub const ENFORCEMENT_CLOSURE_MIN_DAYS: u32 = 74;
}

/// `packages/constants/src/EntranceSoundConstants.ts`
pub mod entrance_sound_constants {
    pub const ENTRANCE_SOUND_EXTENSIONS: &[&str] = &["mp3", "ogg", "m4a", "wav"];
    pub mod entrance_sound_ext_to_mime {
        pub const MP3: &str = "audio/mpeg";
        pub const OGG: &str = "audio/ogg";
        pub const M4A: &str = "audio/mp4";
        pub const WAV: &str = "audio/wav";
        pub const ENTRIES: &[(&str, &str)] = &[("mp3", MP3), ("ogg", OGG), ("m4a", M4A), ("wav", WAV)];
    }
    pub const ENTRANCE_SOUND_MAX_BYTES: u32 = 1048576;
    pub const ENTRANCE_SOUND_MAX_DURATION_MS: u32 = 5200;
    pub const ENTRANCE_SOUND_MAX_PER_USER: u32 = 8;
    pub const ENTRANCE_SOUND_MIN_DURATION_MS: u32 = 100;
    pub const ENTRANCE_SOUND_NAME_MAX_LENGTH: u32 = 32;
}

/// `packages/constants/src/ExternalPlatformConstants.ts`
pub mod external_platform_constants {
    pub const THE_OTHER_PLATFORM: &str = "Discord";
}

/// `packages/constants/src/GatewayConstants.ts`
pub mod gateway_constants {
    pub mod gateway_close_codes {
        pub const UNKNOWN_ERROR: u32 = 4000;
        pub const UNKNOWN_OPCODE: u32 = 4001;
        pub const DECODE_ERROR: u32 = 4002;
        pub const NOT_AUTHENTICATED: u32 = 4003;
        pub const AUTHENTICATION_FAILED: u32 = 4004;
        pub const ALREADY_AUTHENTICATED: u32 = 4005;
        pub const INVALID_SEQ: u32 = 4007;
        pub const RATE_LIMITED: u32 = 4008;
        pub const SESSION_TIMEOUT: u32 = 4009;
        pub const INVALID_SHARD: u32 = 4010;
        pub const SHARDING_REQUIRED: u32 = 4011;
        pub const INVALID_API_VERSION: u32 = 4012;
        pub const ENTRIES: &[(&str, u32)] = &[("UNKNOWN_ERROR", UNKNOWN_ERROR), ("UNKNOWN_OPCODE", UNKNOWN_OPCODE), ("DECODE_ERROR", DECODE_ERROR), ("NOT_AUTHENTICATED", NOT_AUTHENTICATED), ("AUTHENTICATION_FAILED", AUTHENTICATION_FAILED), ("ALREADY_AUTHENTICATED", ALREADY_AUTHENTICATED), ("INVALID_SEQ", INVALID_SEQ), ("RATE_LIMITED", RATE_LIMITED), ("SESSION_TIMEOUT", SESSION_TIMEOUT), ("INVALID_SHARD", INVALID_SHARD), ("SHARDING_REQUIRED", SHARDING_REQUIRED), ("INVALID_API_VERSION", INVALID_API_VERSION)];
    }
    pub mod gateway_error_codes {
        pub const DM_INVALID_CHANNEL_TYPE: &str = "DM_INVALID_CHANNEL_TYPE";
        pub const DM_NOT_RECIPIENT: &str = "DM_NOT_RECIPIENT";
        pub const UNKNOWN_ERROR: &str = "UNKNOWN_ERROR";
        pub const VOICE_CHANNEL_FULL: &str = "VOICE_CHANNEL_FULL";
        pub const VOICE_CHANNEL_NOT_FOUND: &str = "VOICE_CHANNEL_NOT_FOUND";
        pub const VOICE_CONNECTION_LIMIT_REACHED: &str = "VOICE_CONNECTION_LIMIT_REACHED";
        pub const VOICE_CONNECTION_NOT_FOUND: &str = "VOICE_CONNECTION_NOT_FOUND";
        pub const VOICE_E2_EE_REQUIRED: &str = "VOICE_E2EE_REQUIRED";
        pub const VOICE_GUILD_ID_MISSING: &str = "VOICE_GUILD_ID_MISSING";
        pub const VOICE_GUILD_NOT_FOUND: &str = "VOICE_GUILD_NOT_FOUND";
        pub const VOICE_INVALID_CHANNEL_ID: &str = "VOICE_INVALID_CHANNEL_ID";
        pub const VOICE_INVALID_CHANNEL_TYPE: &str = "VOICE_INVALID_CHANNEL_TYPE";
        pub const VOICE_INVALID_GUILD_ID: &str = "VOICE_INVALID_GUILD_ID";
        pub const VOICE_INVALID_STATE: &str = "VOICE_INVALID_STATE";
        pub const VOICE_INVALID_USER_ID: &str = "VOICE_INVALID_USER_ID";
        pub const VOICE_MEMBER_NOT_FOUND: &str = "VOICE_MEMBER_NOT_FOUND";
        pub const VOICE_MEMBER_TIMED_OUT: &str = "VOICE_MEMBER_TIMED_OUT";
        pub const VOICE_MISSING_CONNECTION_ID: &str = "VOICE_MISSING_CONNECTION_ID";
        pub const VOICE_P2_P_CONSENT_REQUIRED: &str = "VOICE_P2P_CONSENT_REQUIRED";
        pub const VOICE_P2_P_UNAVAILABLE: &str = "VOICE_P2P_UNAVAILABLE";
        pub const VOICE_PERMISSION_DENIED: &str = "VOICE_PERMISSION_DENIED";
        pub const VOICE_TOKEN_FAILED: &str = "VOICE_TOKEN_FAILED";
        pub const VOICE_UNCLAIMED_ACCOUNT: &str = "VOICE_UNCLAIMED_ACCOUNT";
        pub const VOICE_ACCOUNT_VERIFICATION_REQUIRED: &str = "VOICE_ACCOUNT_VERIFICATION_REQUIRED";
        pub const VOICE_USER_MISMATCH: &str = "VOICE_USER_MISMATCH";
        pub const VOICE_USER_NOT_IN_VOICE: &str = "VOICE_USER_NOT_IN_VOICE";
        pub const STAGE_CLIENT_UNSUPPORTED: &str = "STAGE_CLIENT_UNSUPPORTED";
        pub const STAGE_FULL: &str = "STAGE_FULL";
        pub const STAGE_CHANNELS_UNAVAILABLE: &str = "STAGE_CHANNELS_UNAVAILABLE";
        pub const ENTRIES: &[(&str, &str)] = &[("DM_INVALID_CHANNEL_TYPE", DM_INVALID_CHANNEL_TYPE), ("DM_NOT_RECIPIENT", DM_NOT_RECIPIENT), ("UNKNOWN_ERROR", UNKNOWN_ERROR), ("VOICE_CHANNEL_FULL", VOICE_CHANNEL_FULL), ("VOICE_CHANNEL_NOT_FOUND", VOICE_CHANNEL_NOT_FOUND), ("VOICE_CONNECTION_LIMIT_REACHED", VOICE_CONNECTION_LIMIT_REACHED), ("VOICE_CONNECTION_NOT_FOUND", VOICE_CONNECTION_NOT_FOUND), ("VOICE_E2EE_REQUIRED", VOICE_E2_EE_REQUIRED), ("VOICE_GUILD_ID_MISSING", VOICE_GUILD_ID_MISSING), ("VOICE_GUILD_NOT_FOUND", VOICE_GUILD_NOT_FOUND), ("VOICE_INVALID_CHANNEL_ID", VOICE_INVALID_CHANNEL_ID), ("VOICE_INVALID_CHANNEL_TYPE", VOICE_INVALID_CHANNEL_TYPE), ("VOICE_INVALID_GUILD_ID", VOICE_INVALID_GUILD_ID), ("VOICE_INVALID_STATE", VOICE_INVALID_STATE), ("VOICE_INVALID_USER_ID", VOICE_INVALID_USER_ID), ("VOICE_MEMBER_NOT_FOUND", VOICE_MEMBER_NOT_FOUND), ("VOICE_MEMBER_TIMED_OUT", VOICE_MEMBER_TIMED_OUT), ("VOICE_MISSING_CONNECTION_ID", VOICE_MISSING_CONNECTION_ID), ("VOICE_P2P_CONSENT_REQUIRED", VOICE_P2_P_CONSENT_REQUIRED), ("VOICE_P2P_UNAVAILABLE", VOICE_P2_P_UNAVAILABLE), ("VOICE_PERMISSION_DENIED", VOICE_PERMISSION_DENIED), ("VOICE_TOKEN_FAILED", VOICE_TOKEN_FAILED), ("VOICE_UNCLAIMED_ACCOUNT", VOICE_UNCLAIMED_ACCOUNT), ("VOICE_ACCOUNT_VERIFICATION_REQUIRED", VOICE_ACCOUNT_VERIFICATION_REQUIRED), ("VOICE_USER_MISMATCH", VOICE_USER_MISMATCH), ("VOICE_USER_NOT_IN_VOICE", VOICE_USER_NOT_IN_VOICE), ("STAGE_CLIENT_UNSUPPORTED", STAGE_CLIENT_UNSUPPORTED), ("STAGE_FULL", STAGE_FULL), ("STAGE_CHANNELS_UNAVAILABLE", STAGE_CHANNELS_UNAVAILABLE)];
    }
    pub mod gateway_identify_flags {
        pub const DEBOUNCE_MESSAGE_REACTIONS: u32 = 2;
        pub const CHANNEL_THREADS: u32 = 4;
        pub const GUILD_VISITS: u32 = 8;
        pub const STAGE_CHANNELS: u32 = 16;
        pub const ENTRIES: &[(&str, u32)] = &[("DEBOUNCE_MESSAGE_REACTIONS", DEBOUNCE_MESSAGE_REACTIONS), ("CHANNEL_THREADS", CHANNEL_THREADS), ("GUILD_VISITS", GUILD_VISITS), ("STAGE_CHANNELS", STAGE_CHANNELS)];
    }
    pub mod gateway_opcodes {
        pub const DISPATCH: u32 = 0;
        pub const HEARTBEAT: u32 = 1;
        pub const IDENTIFY: u32 = 2;
        pub const PRESENCE_UPDATE: u32 = 3;
        pub const VOICE_STATE_UPDATE: u32 = 4;
        pub const VOICE_SERVER_PING: u32 = 5;
        pub const RESUME: u32 = 6;
        pub const RECONNECT: u32 = 7;
        pub const REQUEST_GUILD_MEMBERS: u32 = 8;
        pub const INVALID_SESSION: u32 = 9;
        pub const HELLO: u32 = 10;
        pub const HEARTBEAT_ACK: u32 = 11;
        pub const GATEWAY_ERROR: u32 = 12;
        pub const VOICE_SIGNAL: u32 = 13;
        pub const LAZY_REQUEST: u32 = 14;
        pub const REQUEST_GUILD_COUNTS: u32 = 15;
        pub const REQUEST_CHANNEL_MEMBER_COUNTS: u32 = 16;
        pub const REQUEST_FORUM_UNREADS: u32 = 28;
        pub const ENTRIES: &[(&str, u32)] = &[("DISPATCH", DISPATCH), ("HEARTBEAT", HEARTBEAT), ("IDENTIFY", IDENTIFY), ("PRESENCE_UPDATE", PRESENCE_UPDATE), ("VOICE_STATE_UPDATE", VOICE_STATE_UPDATE), ("VOICE_SERVER_PING", VOICE_SERVER_PING), ("RESUME", RESUME), ("RECONNECT", RECONNECT), ("REQUEST_GUILD_MEMBERS", REQUEST_GUILD_MEMBERS), ("INVALID_SESSION", INVALID_SESSION), ("HELLO", HELLO), ("HEARTBEAT_ACK", HEARTBEAT_ACK), ("GATEWAY_ERROR", GATEWAY_ERROR), ("VOICE_SIGNAL", VOICE_SIGNAL), ("LAZY_REQUEST", LAZY_REQUEST), ("REQUEST_GUILD_COUNTS", REQUEST_GUILD_COUNTS), ("REQUEST_CHANNEL_MEMBER_COUNTS", REQUEST_CHANNEL_MEMBER_COUNTS), ("REQUEST_FORUM_UNREADS", REQUEST_FORUM_UNREADS)];
    }
    pub const LARGE_GUILD_THRESHOLD: u32 = 250;
    pub const MEMBER_LIST_RANGE_MAX_END: u32 = 100000;
    pub const MEMBER_LIST_RANGE_MAX_SPAN: u32 = 99;
    pub const MEMBER_LIST_RANGE_PAGE_SIZE: u32 = 100;
    pub const MEMBER_LIST_RANGE_WINDOW_OVERSCAN_PAGES: u32 = 1;
}

/// `packages/constants/src/GiftCodeConstants.ts`
pub mod gift_code_constants {
    pub const MAX_GIFT_CODES_PER_REQUEST: u32 = 100;
    pub const MAX_GIFT_DURATION_QUANTITY: u32 = 3650;
}

/// `packages/constants/src/GuildConstants.ts`
pub mod guild_constants {
    pub const CONTENT_WARNING_TEXT_MAX_LENGTH: u32 = 200;
    pub mod content_warning_level {
        pub const INHERIT: u32 = 0;
        pub const CONTENT_WARNING: u32 = 1;
        pub const ENTRIES: &[(&str, u32)] = &[("INHERIT", INHERIT), ("CONTENT_WARNING", CONTENT_WARNING)];
    }
    pub const GUILD_MEMBERS_REINDEX_AFTER_TIMESTAMP: u32 = 1779557400;
    pub mod guild_explicit_content_filter_types {
        pub const DISABLED: u32 = 0;
        pub const MEMBERS_WITHOUT_ROLES: u32 = 1;
        pub const ALL_MEMBERS: u32 = 2;
        pub const ENTRIES: &[(&str, u32)] = &[("DISABLED", DISABLED), ("MEMBERS_WITHOUT_ROLES", MEMBERS_WITHOUT_ROLES), ("ALL_MEMBERS", ALL_MEMBERS)];
    }
    pub mod guild_features {
        pub const ANIMATED_ICON: &str = "ANIMATED_ICON";
        pub const ANIMATED_BANNER: &str = "ANIMATED_BANNER";
        pub const AUDIO_BITRATE_128_KBPS: &str = "AUDIO_BITRATE_128_KBPS";
        pub const AUDIO_BITRATE_256_KBPS: &str = "AUDIO_BITRATE_256_KBPS";
        pub const AUDIO_BITRATE_384_KBPS: &str = "AUDIO_BITRATE_384_KBPS";
        pub const BANNER: &str = "BANNER";
        pub const CLONE_EMOJI_DISABLED: &str = "CLONE_EMOJI_DISABLED";
        pub const CLONE_EMOJI_ENABLED: &str = "CLONE_EMOJI_ENABLED";
        pub const CLONE_STICKER_DISABLED: &str = "CLONE_STICKER_DISABLED";
        pub const CLONE_STICKER_ENABLED: &str = "CLONE_STICKER_ENABLED";
        pub const DETACHED_BANNER: &str = "DETACHED_BANNER";
        pub const INVITE_SPLASH: &str = "INVITE_SPLASH";
        pub const INVITES_DISABLED: &str = "INVITES_DISABLED";
        pub const RAID_DETECTED: &str = "RAID_DETECTED";
        pub const TEXT_CHANNEL_FLEXIBLE_NAMES: &str = "TEXT_CHANNEL_FLEXIBLE_NAMES";
        pub const HIDE_OWNER_CROWN: &str = "HIDE_OWNER_CROWN";
        pub const MORE_EMOJI: &str = "MORE_EMOJI";
        pub const MORE_STICKERS: &str = "MORE_STICKERS";
        pub const UNLIMITED_EMOJI: &str = "UNLIMITED_EMOJI";
        pub const UNLIMITED_STICKERS: &str = "UNLIMITED_STICKERS";
        pub const EXPRESSION_PURGE_ALLOWED: &str = "EXPRESSION_PURGE_ALLOWED";
        pub const VANITY_URL: &str = "VANITY_URL";
        pub const DISCOVERABLE: &str = "DISCOVERABLE";
        pub const PARTNERED: &str = "PARTNERED";
        pub const VERIFIED: &str = "VERIFIED";
        pub const VIP_VOICE: &str = "VIP_VOICE";
        pub const VOICE_E2_EE: &str = "VOICE_E2EE";
        pub const UNAVAILABLE_FOR_EVERYONE: &str = "UNAVAILABLE_FOR_EVERYONE";
        pub const UNAVAILABLE_FOR_EVERYONE_BUT_STAFF: &str = "UNAVAILABLE_FOR_EVERYONE_BUT_STAFF";
        pub const UNAVAILABLE_HIDDEN: &str = "UNAVAILABLE_HIDDEN";
        pub const VISIONARY: &str = "VISIONARY";
        pub const LARGE_GUILD_OVERRIDE: &str = "LARGE_GUILD_OVERRIDE";
        pub const VERY_LARGE_GUILD: &str = "VERY_LARGE_GUILD";
        pub const ANNOUNCEMENT_CHANNELS_DISABLED: &str = "ANNOUNCEMENT_CHANNELS_DISABLED";
        pub const VISITS_ENABLED: &str = "VISITS_ENABLED";
        pub const MEMBER_DMS_DISABLED: &str = "MEMBER_DMS_DISABLED";
        pub const PLANNED_JOIN_WAVES: &str = "PLANNED_JOIN_WAVES";
        pub const STAGE_CHANNELS: &str = "STAGE_CHANNELS";
        pub const STAGE_CHANNELS_DISABLED: &str = "STAGE_CHANNELS_DISABLED";
        pub const SELF_ASSIGNABLE_ROLES: &str = "SELF_ASSIGNABLE_ROLES";
        pub const SELF_ASSIGNABLE_ROLES_ENABLED: &str = "SELF_ASSIGNABLE_ROLES_ENABLED";
        pub const POLLS: &str = "POLLS";
        pub const ENTRIES: &[(&str, &str)] = &[("ANIMATED_ICON", ANIMATED_ICON), ("ANIMATED_BANNER", ANIMATED_BANNER), ("AUDIO_BITRATE_128_KBPS", AUDIO_BITRATE_128_KBPS), ("AUDIO_BITRATE_256_KBPS", AUDIO_BITRATE_256_KBPS), ("AUDIO_BITRATE_384_KBPS", AUDIO_BITRATE_384_KBPS), ("BANNER", BANNER), ("CLONE_EMOJI_DISABLED", CLONE_EMOJI_DISABLED), ("CLONE_EMOJI_ENABLED", CLONE_EMOJI_ENABLED), ("CLONE_STICKER_DISABLED", CLONE_STICKER_DISABLED), ("CLONE_STICKER_ENABLED", CLONE_STICKER_ENABLED), ("DETACHED_BANNER", DETACHED_BANNER), ("INVITE_SPLASH", INVITE_SPLASH), ("INVITES_DISABLED", INVITES_DISABLED), ("RAID_DETECTED", RAID_DETECTED), ("TEXT_CHANNEL_FLEXIBLE_NAMES", TEXT_CHANNEL_FLEXIBLE_NAMES), ("HIDE_OWNER_CROWN", HIDE_OWNER_CROWN), ("MORE_EMOJI", MORE_EMOJI), ("MORE_STICKERS", MORE_STICKERS), ("UNLIMITED_EMOJI", UNLIMITED_EMOJI), ("UNLIMITED_STICKERS", UNLIMITED_STICKERS), ("EXPRESSION_PURGE_ALLOWED", EXPRESSION_PURGE_ALLOWED), ("VANITY_URL", VANITY_URL), ("DISCOVERABLE", DISCOVERABLE), ("PARTNERED", PARTNERED), ("VERIFIED", VERIFIED), ("VIP_VOICE", VIP_VOICE), ("VOICE_E2EE", VOICE_E2_EE), ("UNAVAILABLE_FOR_EVERYONE", UNAVAILABLE_FOR_EVERYONE), ("UNAVAILABLE_FOR_EVERYONE_BUT_STAFF", UNAVAILABLE_FOR_EVERYONE_BUT_STAFF), ("UNAVAILABLE_HIDDEN", UNAVAILABLE_HIDDEN), ("VISIONARY", VISIONARY), ("LARGE_GUILD_OVERRIDE", LARGE_GUILD_OVERRIDE), ("VERY_LARGE_GUILD", VERY_LARGE_GUILD), ("ANNOUNCEMENT_CHANNELS_DISABLED", ANNOUNCEMENT_CHANNELS_DISABLED), ("VISITS_ENABLED", VISITS_ENABLED), ("MEMBER_DMS_DISABLED", MEMBER_DMS_DISABLED), ("PLANNED_JOIN_WAVES", PLANNED_JOIN_WAVES), ("STAGE_CHANNELS", STAGE_CHANNELS), ("STAGE_CHANNELS_DISABLED", STAGE_CHANNELS_DISABLED), ("SELF_ASSIGNABLE_ROLES", SELF_ASSIGNABLE_ROLES), ("SELF_ASSIGNABLE_ROLES_ENABLED", SELF_ASSIGNABLE_ROLES_ENABLED), ("POLLS", POLLS)];
    }
    pub mod guild_mfa_level {
        pub const NONE: u32 = 0;
        pub const ELEVATED: u32 = 1;
        pub const ENTRIES: &[(&str, u32)] = &[("NONE", NONE), ("ELEVATED", ELEVATED)];
    }
    pub mod guild_member_profile_flags {
        pub const AVATAR_UNSET: u32 = 1;
        pub const BANNER_UNSET: u32 = 2;
        pub const ENTRIES: &[(&str, u32)] = &[("AVATAR_UNSET", AVATAR_UNSET), ("BANNER_UNSET", BANNER_UNSET)];
    }
    pub mod guild_member_profile_flags_descriptions {
        pub const AVATAR_UNSET: &str = "Guild member avatar is unset";
        pub const BANNER_UNSET: &str = "Guild member banner is unset";
        pub const ENTRIES: &[(&str, &str)] = &[("AVATAR_UNSET", AVATAR_UNSET), ("BANNER_UNSET", BANNER_UNSET)];
    }
    pub mod guild_nsfw_level {
        pub const SAFE: u32 = 0;
        pub const AGE_RESTRICTED: u32 = 3;
        pub const ENTRIES: &[(&str, u32)] = &[("SAFE", SAFE), ("AGE_RESTRICTED", AGE_RESTRICTED)];
    }
    pub mod guild_operations {
        pub const PUSH_NOTIFICATIONS: u32 = 1;
        pub const EVERYONE_MENTIONS: u32 = 2;
        pub const TYPING_EVENTS: u32 = 4;
        pub const INSTANT_INVITES: u32 = 8;
        pub const SEND_MESSAGE: u32 = 16;
        pub const REACTIONS: u32 = 32;
        pub const MEMBER_LIST_UPDATES: u32 = 64;
        pub const POLLS: u32 = 128;
        pub const ENTRIES: &[(&str, u32)] = &[("PUSH_NOTIFICATIONS", PUSH_NOTIFICATIONS), ("EVERYONE_MENTIONS", EVERYONE_MENTIONS), ("TYPING_EVENTS", TYPING_EVENTS), ("INSTANT_INVITES", INSTANT_INVITES), ("SEND_MESSAGE", SEND_MESSAGE), ("REACTIONS", REACTIONS), ("MEMBER_LIST_UPDATES", MEMBER_LIST_UPDATES), ("POLLS", POLLS)];
    }
    pub mod guild_operations_descriptions {
        pub const PUSH_NOTIFICATIONS: &str = "Allow push notifications for this guild";
        pub const EVERYONE_MENTIONS: &str = "Allow @everyone mentions in this guild";
        pub const TYPING_EVENTS: &str = "Enable typing indicator events";
        pub const INSTANT_INVITES: &str = "Allow creation of instant invites";
        pub const SEND_MESSAGE: &str = "Allow sending messages in the guild";
        pub const REACTIONS: &str = "Allow adding reactions to messages";
        pub const MEMBER_LIST_UPDATES: &str = "Enable member list update events";
        pub const POLLS: &str = "Allow voting on polls";
        pub const ENTRIES: &[(&str, &str)] = &[("PUSH_NOTIFICATIONS", PUSH_NOTIFICATIONS), ("EVERYONE_MENTIONS", EVERYONE_MENTIONS), ("TYPING_EVENTS", TYPING_EVENTS), ("INSTANT_INVITES", INSTANT_INVITES), ("SEND_MESSAGE", SEND_MESSAGE), ("REACTIONS", REACTIONS), ("MEMBER_LIST_UPDATES", MEMBER_LIST_UPDATES), ("POLLS", POLLS)];
    }
    pub mod guild_splash_card_alignment {
        pub const CENTER: u32 = 0;
        pub const LEFT: u32 = 1;
        pub const RIGHT: u32 = 2;
        pub const ENTRIES: &[(&str, u32)] = &[("CENTER", CENTER), ("LEFT", LEFT), ("RIGHT", RIGHT)];
    }
    pub mod guild_verification_level {
        pub const NONE: u32 = 0;
        pub const LOW: u32 = 1;
        pub const MEDIUM: u32 = 2;
        pub const HIGH: u32 = 3;
        pub const ENTRIES: &[(&str, u32)] = &[("NONE", NONE), ("LOW", LOW), ("MEDIUM", MEDIUM), ("HIGH", HIGH)];
    }
    pub mod join_source_types {
        pub const CREATOR: u32 = 0;
        pub const INSTANT_INVITE: u32 = 1;
        pub const VANITY_URL: u32 = 2;
        pub const BOT_INVITE: u32 = 3;
        pub const ADMIN_FORCE_ADD: u32 = 4;
        pub const DISCOVERY: u32 = 6;
        pub const ENTRIES: &[(&str, u32)] = &[("CREATOR", CREATOR), ("INSTANT_INVITE", INSTANT_INVITE), ("VANITY_URL", VANITY_URL), ("BOT_INVITE", BOT_INVITE), ("ADMIN_FORCE_ADD", ADMIN_FORCE_ADD), ("DISCOVERY", DISCOVERY)];
    }
    pub const MAX_SELF_ASSIGNABLE_ROLES_PER_SECTION: u32 = 25;
    pub const MAX_SELF_ASSIGNABLE_ROLE_SECTIONS: u32 = 10;
    pub const ROLES_PAGE_MENTION_PLAIN_TEXT: &str = "#roles";
    pub const ROLES_PAGE_MENTION_TOKEN: &str = "<id:roles>";
    pub const SELF_ASSIGNABLE_ROLE_DESCRIPTION_MAX_LENGTH: u32 = 100;
    pub const SELF_ASSIGNABLE_ROLE_SECTION_AUDIT_KEYS: &[&str] = &["self_assignable_role_ids", "self_assignable_role_descriptions", "self_assignable_role_section_contents", "self_assignable_role_section_max_roles", "self_assignable_required_role_ids"];
    pub const SELF_ASSIGNABLE_ROLE_SECTION_CONTENT_MAX_LENGTH: u32 = 1000;
    pub mod system_channel_flags {
        pub const SUPPRESS_JOIN_NOTIFICATIONS: u32 = 1;
        pub const ENTRIES: &[(&str, u32)] = &[("SUPPRESS_JOIN_NOTIFICATIONS", SUPPRESS_JOIN_NOTIFICATIONS)];
    }
    pub mod system_channel_flags_descriptions {
        pub const SUPPRESS_JOIN_NOTIFICATIONS: &str = "Suppress member join notifications in system channel";
        pub const ENTRIES: &[(&str, &str)] = &[("SUPPRESS_JOIN_NOTIFICATIONS", SUPPRESS_JOIN_NOTIFICATIONS)];
    }
}

/// `packages/constants/src/GuildVerificationRules.ts`
pub mod guild_verification_rules {
    pub const GUILD_VERIFICATION_MIN_ACCOUNT_AGE_MS: u32 = 300000;
    pub const GUILD_VERIFICATION_MIN_MEMBERSHIP_MS: u32 = 600000;
    pub mod guild_verification_wait_reason {
        pub const ACCOUNT_TOO_NEW: &str = "ACCOUNT_TOO_NEW";
        pub const NOT_MEMBER_LONG_ENOUGH: &str = "NOT_MEMBER_LONG_ENOUGH";
        pub const ENTRIES: &[(&str, &str)] = &[("ACCOUNT_TOO_NEW", ACCOUNT_TOO_NEW), ("NOT_MEMBER_LONG_ENOUGH", NOT_MEMBER_LONG_ENOUGH)];
    }
}

/// `packages/constants/src/GuildVisitConstants.ts`
pub mod guild_visit_constants {
    pub const GUILD_VISITOR_PERMISSIONS_MASK: u64 = 66560;
    pub const GUILD_VISIT_OPEN_REFRESH_SECONDS: u32 = 86400;
    pub const GUILD_VISIT_TTL_SECONDS: u32 = 1209600;
    pub mod guild_visit_end_reasons {
        pub const LEFT: &str = "left";
        pub const JOINED: &str = "joined";
        pub const REPLACED: &str = "replaced";
        pub const BANNED: &str = "banned";
        pub const DISABLED: &str = "disabled";
        pub const AGE_RESTRICTED: &str = "age_restricted";
        pub const EXPIRED: &str = "expired";
        pub const INVITE_REVOKED: &str = "invite_revoked";
        pub const BUSY: &str = "busy";
        pub const ENTRIES: &[(&str, &str)] = &[("LEFT", LEFT), ("JOINED", JOINED), ("REPLACED", REPLACED), ("BANNED", BANNED), ("DISABLED", DISABLED), ("AGE_RESTRICTED", AGE_RESTRICTED), ("EXPIRED", EXPIRED), ("INVITE_REVOKED", INVITE_REVOKED), ("BUSY", BUSY)];
    }
    pub mod guild_visit_sources {
        pub const INVITE: u32 = 1;
        pub const VANITY_URL: u32 = 2;
        pub const DISCOVERY: u32 = 3;
        pub const OPERATOR: u32 = 4;
        pub const ENTRIES: &[(&str, u32)] = &[("INVITE", INVITE), ("VANITY_URL", VANITY_URL), ("DISCOVERY", DISCOVERY), ("OPERATOR", OPERATOR)];
    }
}

/// `packages/constants/src/Headers.ts`
pub mod headers {
    pub mod headers {
        pub const CONTENT_TYPE: &str = "Content-Type";
        pub const CONTENT_LENGTH: &str = "Content-Length";
        pub const AUTHORIZATION: &str = "Authorization";
        pub const ACCEPT: &str = "Accept";
        pub const ORIGIN: &str = "Origin";
        pub const ACCEPT_LANGUAGE: &str = "Accept-Language";
        pub const CACHE_CONTROL: &str = "Cache-Control";
        pub const ETAG: &str = "ETag";
        pub const LAST_MODIFIED: &str = "Last-Modified";
        pub const IF_NONE_MATCH: &str = "If-None-Match";
        pub const IF_MODIFIED_SINCE: &str = "If-Modified-Since";
        pub const USER_AGENT: &str = "User-Agent";
        pub const X_REQUEST_ID: &str = "X-Request-ID";
        pub const X_REQUESTED_WITH: &str = "X-Requested-With";
        pub const X_CONTENT_TYPE_OPTIONS: &str = "X-Content-Type-Options";
        pub const X_FRAME_OPTIONS: &str = "X-Frame-Options";
        pub const X_FLUXER_CAPABILITIES: &str = "X-Fluxer-Capabilities";
        pub const X_FLUXER_FEATURES: &str = "X-Fluxer-Features";
        pub const X_FLUXER_PLATFORM: &str = "X-Fluxer-Platform";
        pub const X_FLUXER_SUDO_MODE_JWT: &str = "X-Fluxer-Sudo-Mode-JWT";
        pub const X_FLUXER_VERSION: &str = "X-Fluxer-Version";
        pub const X_CAPTCHA_ID: &str = "X-Captcha-Id";
        pub const X_CAPTCHA_TOKEN: &str = "X-Captcha-Token";
        pub const X_AUDIT_LOG_REASON: &str = "X-Audit-Log-Reason";
        pub const ENTRIES: &[(&str, &str)] = &[("CONTENT_TYPE", CONTENT_TYPE), ("CONTENT_LENGTH", CONTENT_LENGTH), ("AUTHORIZATION", AUTHORIZATION), ("ACCEPT", ACCEPT), ("ORIGIN", ORIGIN), ("ACCEPT_LANGUAGE", ACCEPT_LANGUAGE), ("CACHE_CONTROL", CACHE_CONTROL), ("ETAG", ETAG), ("LAST_MODIFIED", LAST_MODIFIED), ("IF_NONE_MATCH", IF_NONE_MATCH), ("IF_MODIFIED_SINCE", IF_MODIFIED_SINCE), ("USER_AGENT", USER_AGENT), ("X_REQUEST_ID", X_REQUEST_ID), ("X_REQUESTED_WITH", X_REQUESTED_WITH), ("X_CONTENT_TYPE_OPTIONS", X_CONTENT_TYPE_OPTIONS), ("X_FRAME_OPTIONS", X_FRAME_OPTIONS), ("X_FLUXER_CAPABILITIES", X_FLUXER_CAPABILITIES), ("X_FLUXER_FEATURES", X_FLUXER_FEATURES), ("X_FLUXER_PLATFORM", X_FLUXER_PLATFORM), ("X_FLUXER_SUDO_MODE_JWT", X_FLUXER_SUDO_MODE_JWT), ("X_FLUXER_VERSION", X_FLUXER_VERSION), ("X_CAPTCHA_ID", X_CAPTCHA_ID), ("X_CAPTCHA_TOKEN", X_CAPTCHA_TOKEN), ("X_AUDIT_LOG_REASON", X_AUDIT_LOG_REASON)];
    }
}

/// `packages/constants/src/HttpConstants.ts`
pub mod http_constants {
    pub mod http_status {
        pub const OK: u32 = 200;
        pub const CREATED: u32 = 201;
        pub const ACCEPTED: u32 = 202;
        pub const NO_CONTENT: u32 = 204;
        pub const MOVED_PERMANENTLY: u32 = 301;
        pub const FOUND: u32 = 302;
        pub const SEE_OTHER: u32 = 303;
        pub const NOT_MODIFIED: u32 = 304;
        pub const TEMPORARY_REDIRECT: u32 = 307;
        pub const PERMANENT_REDIRECT: u32 = 308;
        pub const BAD_REQUEST: u32 = 400;
        pub const UNAUTHORIZED: u32 = 401;
        pub const FORBIDDEN: u32 = 403;
        pub const NOT_FOUND: u32 = 404;
        pub const METHOD_NOT_ALLOWED: u32 = 405;
        pub const CONFLICT: u32 = 409;
        pub const GONE: u32 = 410;
        pub const PAYLOAD_TOO_LARGE: u32 = 413;
        pub const TOO_MANY_REQUESTS: u32 = 429;
        pub const INTERNAL_SERVER_ERROR: u32 = 500;
        pub const NOT_IMPLEMENTED: u32 = 501;
        pub const BAD_GATEWAY: u32 = 502;
        pub const SERVICE_UNAVAILABLE: u32 = 503;
        pub const GATEWAY_TIMEOUT: u32 = 504;
        pub const ENTRIES: &[(&str, u32)] = &[("OK", OK), ("CREATED", CREATED), ("ACCEPTED", ACCEPTED), ("NO_CONTENT", NO_CONTENT), ("MOVED_PERMANENTLY", MOVED_PERMANENTLY), ("FOUND", FOUND), ("SEE_OTHER", SEE_OTHER), ("NOT_MODIFIED", NOT_MODIFIED), ("TEMPORARY_REDIRECT", TEMPORARY_REDIRECT), ("PERMANENT_REDIRECT", PERMANENT_REDIRECT), ("BAD_REQUEST", BAD_REQUEST), ("UNAUTHORIZED", UNAUTHORIZED), ("FORBIDDEN", FORBIDDEN), ("NOT_FOUND", NOT_FOUND), ("METHOD_NOT_ALLOWED", METHOD_NOT_ALLOWED), ("CONFLICT", CONFLICT), ("GONE", GONE), ("PAYLOAD_TOO_LARGE", PAYLOAD_TOO_LARGE), ("TOO_MANY_REQUESTS", TOO_MANY_REQUESTS), ("INTERNAL_SERVER_ERROR", INTERNAL_SERVER_ERROR), ("NOT_IMPLEMENTED", NOT_IMPLEMENTED), ("BAD_GATEWAY", BAD_GATEWAY), ("SERVICE_UNAVAILABLE", SERVICE_UNAVAILABLE), ("GATEWAY_TIMEOUT", GATEWAY_TIMEOUT)];
    }
    pub mod mime_type {
        pub const JSON: &str = "application/json";
        pub const PDF: &str = "application/pdf";
        pub const PLAIN: &str = "text/plain";
        pub const HTML: &str = "text/html";
        pub const CSS: &str = "text/css";
        pub const PNG: &str = "image/png";
        pub const JPEG: &str = "image/jpeg";
        pub const GIF: &str = "image/gif";
        pub const WEBP: &str = "image/webp";
        pub const SVG: &str = "image/svg+xml";
        pub const MP3: &str = "audio/mpeg";
        pub const WAV: &str = "audio/wav";
        pub const MP4: &str = "video/mp4";
        pub const ENTRIES: &[(&str, &str)] = &[("JSON", JSON), ("PDF", PDF), ("PLAIN", PLAIN), ("HTML", HTML), ("CSS", CSS), ("PNG", PNG), ("JPEG", JPEG), ("GIF", GIF), ("WEBP", WEBP), ("SVG", SVG), ("MP3", MP3), ("WAV", WAV), ("MP4", MP4)];
    }
    pub const REDIRECT_STATUS_CODES: &[u32] = &[301, 302, 303, 307, 308];
}

/// `packages/constants/src/JumpConstants.ts`
pub mod jump_constants {
    pub mod jump_types {
        pub const ANIMATED: &str = "ANIMATED";
        pub const INSTANT: &str = "INSTANT";
        pub const NONE: &str = "NONE";
        pub const ENTRIES: &[(&str, &str)] = &[("ANIMATED", ANIMATED), ("INSTANT", INSTANT), ("NONE", NONE)];
    }
}

/// `packages/constants/src/LimitConfigMetadata.ts`
pub mod limit_config_metadata {
    pub mod limit_category_labels {
        pub const MESSAGES: &str = "Messages";
        pub const GUILDS: &str = "Guilds";
        pub const CHANNELS: &str = "Channels";
        pub const EXPRESSIONS: &str = "Expressions & Stickers";
        pub const FILES: &str = "Files & Attachments";
        pub const SOCIAL: &str = "Social & Private";
        pub const MEDIA: &str = "Voice & Video";
        pub const FEATURES: &str = "Feature Toggles";
        pub const ENTRIES: &[(&str, &str)] = &[("messages", MESSAGES), ("guilds", GUILDS), ("channels", CHANNELS), ("expressions", EXPRESSIONS), ("files", FILES), ("social", SOCIAL), ("media", MEDIA), ("features", FEATURES)];
    }
    pub const LIMIT_KEYS: &[&str] = &["avatar_max_size", "emoji_max_size", "feature_animated_avatar", "feature_animated_banner", "feature_custom_discriminator", "feature_custom_notification_sounds", "feature_early_access", "feature_global_expressions", "feature_guild_create", "feature_higher_video_quality", "feature_per_guild_profiles", "feature_voice_entrance_sounds", "guild_visit_history_days_unverified", "max_attachments_per_message", "max_bio_length", "max_bookmarks", "max_bot_attachment_file_size", "max_camera_resolution", "max_channels_per_category", "max_custom_backgrounds", "max_embeds_per_message", "max_favorite_meme_tags", "max_favorite_memes", "max_group_dm_recipients", "max_group_dms_per_user", "max_guild_channels", "max_guild_emojis", "max_guild_emojis_animated_more", "max_guild_emojis_animated", "max_guild_emojis_static_more", "max_guild_emojis_static", "max_guild_invites", "max_guild_members", "max_guild_roles", "max_guild_stickers_more", "max_guild_stickers", "max_guild_visits", "max_guilds", "max_attachment_file_size", "max_message_length", "max_poll_question_length", "max_poll_answers", "max_poll_answer_length", "max_poll_votes_per_answer", "max_poll_duration_hours", "max_private_channels_per_user", "max_reactions_per_message", "max_relationships", "max_screen_share_bitrate", "max_screen_share_frame_rate", "max_screen_share_resolution", "max_users_per_message_reaction", "max_voice_message_duration", "max_webhooks_per_channel", "max_webhooks_per_guild", "sticker_max_size"];
    pub mod limit_key_scopes {
        pub const AVATAR_MAX_SIZE: &str = "user";
        pub const EMOJI_MAX_SIZE: &str = "guild";
        pub const FEATURE_ANIMATED_AVATAR: &str = "user";
        pub const FEATURE_ANIMATED_BANNER: &str = "user";
        pub const FEATURE_CUSTOM_DISCRIMINATOR: &str = "user";
        pub const FEATURE_CUSTOM_NOTIFICATION_SOUNDS: &str = "user";
        pub const FEATURE_EARLY_ACCESS: &str = "user";
        pub const FEATURE_GLOBAL_EXPRESSIONS: &str = "user";
        pub const FEATURE_GUILD_CREATE: &str = "user";
        pub const FEATURE_HIGHER_VIDEO_QUALITY: &str = "user";
        pub const FEATURE_PER_GUILD_PROFILES: &str = "user";
        pub const FEATURE_VOICE_ENTRANCE_SOUNDS: &str = "user";
        pub const GUILD_VISIT_HISTORY_DAYS_UNVERIFIED: &str = "user";
        pub const MAX_ATTACHMENTS_PER_MESSAGE: &str = "both";
        pub const MAX_BIO_LENGTH: &str = "user";
        pub const MAX_BOOKMARKS: &str = "user";
        pub const MAX_BOT_ATTACHMENT_FILE_SIZE: &str = "both";
        pub const MAX_CAMERA_RESOLUTION: &str = "user";
        pub const MAX_CHANNELS_PER_CATEGORY: &str = "guild";
        pub const MAX_CUSTOM_BACKGROUNDS: &str = "user";
        pub const MAX_EMBEDS_PER_MESSAGE: &str = "both";
        pub const MAX_FAVORITE_MEME_TAGS: &str = "user";
        pub const MAX_FAVORITE_MEMES: &str = "user";
        pub const MAX_GROUP_DM_RECIPIENTS: &str = "user";
        pub const MAX_GROUP_DMS_PER_USER: &str = "user";
        pub const MAX_GUILD_CHANNELS: &str = "guild";
        pub const MAX_GUILD_EMOJIS: &str = "guild";
        pub const MAX_GUILD_EMOJIS_ANIMATED_MORE: &str = "guild";
        pub const MAX_GUILD_EMOJIS_ANIMATED: &str = "guild";
        pub const MAX_GUILD_EMOJIS_STATIC_MORE: &str = "guild";
        pub const MAX_GUILD_EMOJIS_STATIC: &str = "guild";
        pub const MAX_GUILD_INVITES: &str = "guild";
        pub const MAX_GUILD_MEMBERS: &str = "guild";
        pub const MAX_GUILD_ROLES: &str = "guild";
        pub const MAX_GUILD_STICKERS_MORE: &str = "guild";
        pub const MAX_GUILD_STICKERS: &str = "guild";
        pub const MAX_GUILD_VISITS: &str = "user";
        pub const MAX_GUILDS: &str = "user";
        pub const MAX_ATTACHMENT_FILE_SIZE: &str = "both";
        pub const MAX_MESSAGE_LENGTH: &str = "both";
        pub const MAX_POLL_QUESTION_LENGTH: &str = "both";
        pub const MAX_POLL_ANSWERS: &str = "both";
        pub const MAX_POLL_ANSWER_LENGTH: &str = "both";
        pub const MAX_POLL_VOTES_PER_ANSWER: &str = "both";
        pub const MAX_POLL_DURATION_HOURS: &str = "both";
        pub const MAX_PRIVATE_CHANNELS_PER_USER: &str = "user";
        pub const MAX_REACTIONS_PER_MESSAGE: &str = "guild";
        pub const MAX_RELATIONSHIPS: &str = "user";
        pub const MAX_SCREEN_SHARE_BITRATE: &str = "user";
        pub const MAX_SCREEN_SHARE_FRAME_RATE: &str = "user";
        pub const MAX_SCREEN_SHARE_RESOLUTION: &str = "user";
        pub const MAX_USERS_PER_MESSAGE_REACTION: &str = "guild";
        pub const MAX_VOICE_MESSAGE_DURATION: &str = "both";
        pub const MAX_WEBHOOKS_PER_CHANNEL: &str = "guild";
        pub const MAX_WEBHOOKS_PER_GUILD: &str = "guild";
        pub const STICKER_MAX_SIZE: &str = "guild";
        pub const ENTRIES: &[(&str, &str)] = &[("avatar_max_size", AVATAR_MAX_SIZE), ("emoji_max_size", EMOJI_MAX_SIZE), ("feature_animated_avatar", FEATURE_ANIMATED_AVATAR), ("feature_animated_banner", FEATURE_ANIMATED_BANNER), ("feature_custom_discriminator", FEATURE_CUSTOM_DISCRIMINATOR), ("feature_custom_notification_sounds", FEATURE_CUSTOM_NOTIFICATION_SOUNDS), ("feature_early_access", FEATURE_EARLY_ACCESS), ("feature_global_expressions", FEATURE_GLOBAL_EXPRESSIONS), ("feature_guild_create", FEATURE_GUILD_CREATE), ("feature_higher_video_quality", FEATURE_HIGHER_VIDEO_QUALITY), ("feature_per_guild_profiles", FEATURE_PER_GUILD_PROFILES), ("feature_voice_entrance_sounds", FEATURE_VOICE_ENTRANCE_SOUNDS), ("guild_visit_history_days_unverified", GUILD_VISIT_HISTORY_DAYS_UNVERIFIED), ("max_attachments_per_message", MAX_ATTACHMENTS_PER_MESSAGE), ("max_bio_length", MAX_BIO_LENGTH), ("max_bookmarks", MAX_BOOKMARKS), ("max_bot_attachment_file_size", MAX_BOT_ATTACHMENT_FILE_SIZE), ("max_camera_resolution", MAX_CAMERA_RESOLUTION), ("max_channels_per_category", MAX_CHANNELS_PER_CATEGORY), ("max_custom_backgrounds", MAX_CUSTOM_BACKGROUNDS), ("max_embeds_per_message", MAX_EMBEDS_PER_MESSAGE), ("max_favorite_meme_tags", MAX_FAVORITE_MEME_TAGS), ("max_favorite_memes", MAX_FAVORITE_MEMES), ("max_group_dm_recipients", MAX_GROUP_DM_RECIPIENTS), ("max_group_dms_per_user", MAX_GROUP_DMS_PER_USER), ("max_guild_channels", MAX_GUILD_CHANNELS), ("max_guild_emojis", MAX_GUILD_EMOJIS), ("max_guild_emojis_animated_more", MAX_GUILD_EMOJIS_ANIMATED_MORE), ("max_guild_emojis_animated", MAX_GUILD_EMOJIS_ANIMATED), ("max_guild_emojis_static_more", MAX_GUILD_EMOJIS_STATIC_MORE), ("max_guild_emojis_static", MAX_GUILD_EMOJIS_STATIC), ("max_guild_invites", MAX_GUILD_INVITES), ("max_guild_members", MAX_GUILD_MEMBERS), ("max_guild_roles", MAX_GUILD_ROLES), ("max_guild_stickers_more", MAX_GUILD_STICKERS_MORE), ("max_guild_stickers", MAX_GUILD_STICKERS), ("max_guild_visits", MAX_GUILD_VISITS), ("max_guilds", MAX_GUILDS), ("max_attachment_file_size", MAX_ATTACHMENT_FILE_SIZE), ("max_message_length", MAX_MESSAGE_LENGTH), ("max_poll_question_length", MAX_POLL_QUESTION_LENGTH), ("max_poll_answers", MAX_POLL_ANSWERS), ("max_poll_answer_length", MAX_POLL_ANSWER_LENGTH), ("max_poll_votes_per_answer", MAX_POLL_VOTES_PER_ANSWER), ("max_poll_duration_hours", MAX_POLL_DURATION_HOURS), ("max_private_channels_per_user", MAX_PRIVATE_CHANNELS_PER_USER), ("max_reactions_per_message", MAX_REACTIONS_PER_MESSAGE), ("max_relationships", MAX_RELATIONSHIPS), ("max_screen_share_bitrate", MAX_SCREEN_SHARE_BITRATE), ("max_screen_share_frame_rate", MAX_SCREEN_SHARE_FRAME_RATE), ("max_screen_share_resolution", MAX_SCREEN_SHARE_RESOLUTION), ("max_users_per_message_reaction", MAX_USERS_PER_MESSAGE_REACTION), ("max_voice_message_duration", MAX_VOICE_MESSAGE_DURATION), ("max_webhooks_per_channel", MAX_WEBHOOKS_PER_CHANNEL), ("max_webhooks_per_guild", MAX_WEBHOOKS_PER_GUILD), ("sticker_max_size", STICKER_MAX_SIZE)];
    }
}

/// `packages/constants/src/LimitConstants.ts`
pub mod limit_constants {
    pub const ATTACHMENT_MAX_SIZE_BOT: u32 = 52428800;
    pub const ATTACHMENT_MAX_SIZE_NON_PREMIUM: u32 = 26214400;
    pub const ATTACHMENT_MAX_SIZE_PREMIUM: u32 = 524288000;
    pub const ATTACHMENT_UPLOAD_CHUNK_THRESHOLD: u32 = 10485760;
    pub const ATTACHMENT_UPLOAD_MAX_CHUNKS: u32 = 10000;
    pub const AVATAR_MAX_SIZE: u32 = 10485760;
    pub const BASE64_IMAGE_MAX_SIZE: u32 = 104857600;
    pub const CHANNEL_RATE_LIMIT_PER_USER_MAX: u32 = 21600;
    pub const CHANNEL_RATE_LIMIT_PER_USER_MIN: u32 = 0;
    pub const CHANNEL_TOPIC_MAX_LENGTH: u32 = 1024;
    pub const CHANNEL_TOPIC_MIN_LENGTH: u32 = 1;
    pub const EMOJI_MAX_SIZE: u32 = 524288;
    pub const MAX_APPLICATIONS_PER_USER: u32 = 25;
    pub const MAX_APPLICATION_REDIRECT_URIS: u32 = 10;
    pub const MAX_ATTACHMENTS_PER_MESSAGE: u32 = 10;
    pub const MAX_ATTACHMENT_ALT_TEXT_LENGTH: u32 = 4096;
    pub const MAX_BIO_LENGTH: u32 = 320;
    pub const MAX_BIO_LENGTH_CEILING: u32 = 1000;
    pub const MAX_BOOKMARKS_NON_PREMIUM: u32 = 50;
    pub const MAX_BOOKMARKS_PREMIUM: u32 = 300;
    pub const MAX_CAMERA_RESOLUTION: u32 = 720;
    pub const MAX_CAMERA_RESOLUTION_CEILING: u32 = 1080;
    pub const MAX_CHANNELS_PER_CATEGORY: u32 = 50;
    pub const MAX_CHANNEL_OVERRIDES: u32 = 10000;
    pub const MAX_CODE_HIGHLIGHT_OUTPUT_LENGTH: u32 = 200000;
    pub const MAX_CODE_HIGHLIGHT_SOURCE_LENGTH: u32 = 50000;
    pub const MAX_EMBEDS_PER_MESSAGE: u32 = 10;
    pub const MAX_FAVORITE_GIFS: u32 = 10000;
    pub const MAX_FAVORITE_MEMES_NON_PREMIUM: u32 = 50;
    pub const MAX_FAVORITE_MEMES_PREMIUM: u32 = 500;
    pub const MAX_FAVORITE_MEME_TAGS: u32 = 10;
    pub const MAX_GROUP_DMS_PER_USER: u32 = 150;
    pub const MAX_GROUP_DM_OTHER_RECIPIENTS: u32 = 49;
    pub const MAX_GROUP_DM_RECIPIENTS: u32 = 50;
    pub const MAX_GUILDS_PREMIUM: u32 = 200;
    pub const MAX_GUILD_CHANNELS: u32 = 500;
    pub const MAX_GUILD_EMOJIS: u32 = 500;
    pub const MAX_GUILD_EMOJIS_ANIMATED: u32 = 500;
    pub const MAX_GUILD_EMOJIS_ANIMATED_MORE_EMOJI: u32 = 500;
    pub const MAX_GUILD_EMOJIS_STATIC: u32 = 500;
    pub const MAX_GUILD_EMOJIS_STATIC_MORE_EMOJI: u32 = 500;
    pub const MAX_GUILD_EXPRESSION_SLOTS_UNLIMITED: u32 = 999999;
    pub const MAX_GUILD_INVITES: u32 = 1000;
    pub const MAX_GUILD_MEMBERS: u32 = 1000000;
    pub const MAX_GUILD_MEMBERS_VERY_LARGE_GUILD: u32 = 10000000;
    pub const MAX_GUILD_ROLES: u32 = 250;
    pub const MAX_GUILD_STICKERS: u32 = 500;
    pub const MAX_GUILD_STICKERS_MORE_STICKERS: u32 = 500;
    pub const MAX_GUILD_STICKER_TAGS: u32 = 10;
    pub const MAX_INVITE_AGE_SECONDS: u32 = 604800;
    pub const MAX_INVITE_USES: u32 = 100;
    pub const MAX_KATEX_RENDER_CONTROL_SEQUENCE_COUNT: u32 = 64;
    pub const MAX_KATEX_RENDER_SOURCE_LENGTH: u32 = 1024;
    pub const MAX_LOADED_MESSAGES: u32 = 200;
    pub const MAX_MEDIA_DURATION_SECONDS: u32 = 86400;
    pub const MAX_MESSAGES_PER_CHANNEL: u32 = 50;
    pub const MAX_MESSAGE_CACHE_SIZE: u32 = 250;
    pub const MAX_MESSAGE_LENGTH_NON_PREMIUM: u32 = 2000;
    pub const MAX_MESSAGE_LENGTH_PREMIUM: u32 = 4000;
    pub const MAX_POLL_ANSWERS: u32 = 10;
    pub const MAX_POLL_ANSWER_LENGTH: u32 = 55;
    pub const MAX_POLL_DURATION_HOURS: u32 = 768;
    pub const MAX_POLL_QUESTION_LENGTH: u32 = 300;
    pub const MAX_POLL_VOTES_PER_ANSWER: u32 = 1000000;
    pub const MAX_PRIVATE_CHANNELS_PER_USER: u32 = 250;
    pub const MAX_PUSH_SUBSCRIPTIONS_PER_USER: u32 = 100;
    pub const MAX_REACTIONS_PER_MESSAGE: u32 = 30;
    pub const MAX_RELATIONSHIPS: u32 = 1000;
    pub const MAX_SCREEN_SHARE_BITRATE: u32 = 9000000;
    pub const MAX_SCREEN_SHARE_BITRATE_CEILING: u32 = 50000000;
    pub const MAX_SCREEN_SHARE_FRAME_RATE: u32 = 30;
    pub const MAX_SCREEN_SHARE_FRAME_RATE_CEILING: u32 = 120;
    pub const MAX_SCREEN_SHARE_RESOLUTION: u32 = 720;
    pub const MAX_SCREEN_SHARE_RESOLUTION_CEILING: u32 = 2160;
    pub const MAX_TEMP_BAN_DURATION_SECONDS: u32 = 63072000;
    pub const MAX_USERS_PER_MESSAGE_REACTION: u32 = 1000000;
    pub const MAX_VOICE_MESSAGE_DURATION: u32 = 1200;
    pub const MAX_WEBHOOKS_PER_CHANNEL: u32 = 15;
    pub const MAX_WEBHOOKS_PER_GUILD: u32 = 1000;
    pub const MESSAGE_SEARCH_MAX_PAGE: u32 = 400;
    pub const MIN_SCREEN_SHARE_BITRATE_CEILING: u32 = 1000000;
    pub const MIN_TEMP_BAN_DURATION_SECONDS: u32 = 60;
    pub const NEW_MESSAGES_BAR_BUFFER: u32 = 32;
    pub const RTC_REGION_ID_MAX_LENGTH: u32 = 64;
    pub const RTC_REGION_ID_MIN_LENGTH: u32 = 1;
    pub const SAVED_MESSAGES_PAGE_SIZE: u32 = 50;
    pub const STICKER_MAX_SIZE: u32 = 524288;
    pub const TRUNCATED_MESSAGE_VIEW_SIZE: u32 = 100;
    pub const VOICE_CHANNEL_BITRATE_DEFAULT: u32 = 64000;
    pub const VOICE_CHANNEL_BITRATE_MAX: u32 = 384000;
    pub const VOICE_CHANNEL_BITRATE_MAX_128_KBPS: u32 = 128000;
    pub const VOICE_CHANNEL_BITRATE_MAX_256_KBPS: u32 = 256000;
    pub const VOICE_CHANNEL_BITRATE_MAX_384_KBPS: u32 = 384000;
    pub const VOICE_CHANNEL_BITRATE_MAX_STANDARD: u32 = 96000;
    pub const VOICE_CHANNEL_BITRATE_MIN: u32 = 8000;
    pub const VOICE_CHANNEL_CAMERA_USER_LIMIT: u32 = 25;
    pub const VOICE_CHANNEL_CONNECTION_LIMIT_DEFAULT: u32 = 5;
    pub const VOICE_CHANNEL_CONNECTION_LIMIT_MAX: u32 = 100;
    pub const VOICE_CHANNEL_CONNECTION_LIMIT_MIN: u32 = 1;
    pub const VOICE_CHANNEL_USER_LIMIT_MAX: u32 = 99;
    pub const VOICE_CHANNEL_USER_LIMIT_MIN: u32 = 0;
    pub const VOICE_P2_P_MAX_PARTICIPANTS: u32 = 4;
}

/// `packages/constants/src/Locales.ts`
pub mod locales {
    pub const ALL_LOCALES: &[&str] = &["ar", "be", "bg", "bn", "ca", "cs", "da", "de", "el", "en-GB", "en-US", "es-ES", "es-419", "fi", "fil", "fr", "he", "hi", "hr", "hu", "id", "it", "ja", "ko", "lt", "lv", "nl", "no", "pl", "pt-BR", "pt-PT", "ro", "ru", "sk", "sl", "sq", "sv-SE", "th", "tok", "tr", "uk", "vi", "zh-CN", "zh-TW"];
    pub mod locales {
        pub const AR: &str = "ar";
        pub const BE: &str = "be";
        pub const BG: &str = "bg";
        pub const BN: &str = "bn";
        pub const CA: &str = "ca";
        pub const CS: &str = "cs";
        pub const DA: &str = "da";
        pub const DE: &str = "de";
        pub const EL: &str = "el";
        pub const EN_GB: &str = "en-GB";
        pub const EN_US: &str = "en-US";
        pub const ES_ES: &str = "es-ES";
        pub const ES_419: &str = "es-419";
        pub const FI: &str = "fi";
        pub const FIL: &str = "fil";
        pub const FR: &str = "fr";
        pub const HE: &str = "he";
        pub const HI: &str = "hi";
        pub const HR: &str = "hr";
        pub const HU: &str = "hu";
        pub const ID: &str = "id";
        pub const IT: &str = "it";
        pub const JA: &str = "ja";
        pub const KO: &str = "ko";
        pub const LT: &str = "lt";
        pub const LV: &str = "lv";
        pub const NL: &str = "nl";
        pub const NO: &str = "no";
        pub const PL: &str = "pl";
        pub const PT_BR: &str = "pt-BR";
        pub const PT_PT: &str = "pt-PT";
        pub const RO: &str = "ro";
        pub const RU: &str = "ru";
        pub const SK: &str = "sk";
        pub const SL: &str = "sl";
        pub const SQ: &str = "sq";
        pub const SV_SE: &str = "sv-SE";
        pub const TH: &str = "th";
        pub const TOK: &str = "tok";
        pub const TR: &str = "tr";
        pub const UK: &str = "uk";
        pub const VI: &str = "vi";
        pub const ZH_CN: &str = "zh-CN";
        pub const ZH_TW: &str = "zh-TW";
        pub const ENTRIES: &[(&str, &str)] = &[("AR", AR), ("BE", BE), ("BG", BG), ("BN", BN), ("CA", CA), ("CS", CS), ("DA", DA), ("DE", DE), ("EL", EL), ("EN_GB", EN_GB), ("EN_US", EN_US), ("ES_ES", ES_ES), ("ES_419", ES_419), ("FI", FI), ("FIL", FIL), ("FR", FR), ("HE", HE), ("HI", HI), ("HR", HR), ("HU", HU), ("ID", ID), ("IT", IT), ("JA", JA), ("KO", KO), ("LT", LT), ("LV", LV), ("NL", NL), ("NO", NO), ("PL", PL), ("PT_BR", PT_BR), ("PT_PT", PT_PT), ("RO", RO), ("RU", RU), ("SK", SK), ("SL", SL), ("SQ", SQ), ("SV_SE", SV_SE), ("TH", TH), ("TOK", TOK), ("TR", TR), ("UK", UK), ("VI", VI), ("ZH_CN", ZH_CN), ("ZH_TW", ZH_TW)];
    }
    pub const REGIONAL_FORMAT_SYSTEM: &str = "system";
    pub const REGIONAL_FORMAT_LOCALES: &[&str] = &["ar-AE", "ar-EG", "ar-SA", "be-BY", "bg-BG", "bn-BD", "bn-IN", "ca-ES", "cs-CZ", "da-DK", "de-AT", "de-CH", "de-DE", "el-GR", "en-AU", "en-CA", "en-GB", "en-IE", "en-IN", "en-NZ", "en-PH", "en-SG", "en-US", "en-ZA", "es-419", "es-AR", "es-CL", "es-CO", "es-ES", "es-MX", "es-US", "et-EE", "fi-FI", "fil-PH", "fr-BE", "fr-CA", "fr-CH", "fr-FR", "he-IL", "hi-IN", "hr-HR", "hu-HU", "id-ID", "is-IS", "it-CH", "it-IT", "ja-JP", "ko-KR", "lt-LT", "lv-LV", "ms-MY", "nb-NO", "nl-BE", "nl-NL", "pl-PL", "pt-BR", "pt-PT", "ro-RO", "ru-RU", "sk-SK", "sl-SI", "sq-AL", "sr-RS", "sv-FI", "sv-SE", "th-TH", "tr-TR", "uk-UA", "vi-VN", "zh-CN", "zh-HK", "zh-TW"];
}

/// `packages/constants/src/MediaProxyAssetSizes.ts`
pub mod media_proxy_asset_sizes {
    pub const MEDIA_PROXY_AVATAR_SIZE_DEFAULT: u32 = 160;
    pub const MEDIA_PROXY_AVATAR_SIZE_PROFILE: u32 = 240;
    pub const MEDIA_PROXY_ICON_SIZE_DEFAULT: u32 = 160;
    pub const MEDIA_PROXY_PROFILE_BANNER_SIZE_MODAL: u32 = 1024;
    pub const MEDIA_PROXY_PROFILE_BANNER_SIZE_POPOUT: u32 = 600;
}

/// `packages/constants/src/MediaProxyImageSizes.ts`
pub mod media_proxy_image_sizes {
    pub const MEDIA_PROXY_IMAGE_SIZES: &[u32] = &[16, 20, 22, 24, 28, 32, 40, 44, 48, 56, 60, 64, 80, 96, 100, 128, 160, 240, 256, 300, 320, 480, 512, 600, 640, 1024, 1280, 1536, 2048, 3072, 4096, 8192, 16384];
}

/// `packages/constants/src/NotificationConstants.ts`
pub mod notification_constants {
    pub mod message_notifications {
        pub const NULL: i64 = -1;
        pub const ALL_MESSAGES: i64 = 0;
        pub const ONLY_MENTIONS: i64 = 1;
        pub const NO_MESSAGES: i64 = 2;
        pub const INHERIT: i64 = 3;
        pub const ENTRIES: &[(&str, i64)] = &[("NULL", NULL), ("ALL_MESSAGES", ALL_MESSAGES), ("ONLY_MENTIONS", ONLY_MENTIONS), ("NO_MESSAGES", NO_MESSAGES), ("INHERIT", INHERIT)];
    }
}

/// `packages/constants/src/OAuth2Constants.ts`
pub mod o_auth2_constants {
    pub const O_AUTH2_SCOPES: &[&str] = &["identify", "email", "guilds", "connections", "bot"];
}

/// `packages/constants/src/PasskeyConstants.ts`
pub mod passkey_constants {
    pub const PASSKEY_BRIDGE_CHANNEL: &str = "fluxer:passkey-bridge";
    pub const PASSKEY_BRIDGE_PATH: &str = "/passkey-bridge";
    pub const PASSKEY_BRIDGE_RETURN_FRAGMENT_KEY: &str = "passkey-bridge";
}

/// `packages/constants/src/PollConstants.ts`
pub mod poll_constants {
    pub const POLLS_CLIENT_FEATURE: &str = "polls";
    pub const POLL_CHANNEL_TYPES: &[u32] = &[0, 2, 5, 1, 3, 10, 11, 12];
    pub const POLL_DEFAULT_DURATION_HOURS: u32 = 24;
    pub const POLL_FINALIZE_GRACE_MS: u32 = 3000;
    pub const POLL_RESULT_EMBED_TYPE: &str = "poll_result";
    pub mod poll_layout_types {
        pub const DEFAULT: u32 = 1;
        pub const ENTRIES: &[(&str, u32)] = &[("DEFAULT", DEFAULT)];
    }
}

/// `packages/constants/src/QuickSwitcherConstants.ts`
pub mod quick_switcher_constants {
    pub mod quick_switcher_result_types {
        pub const HEADER: &str = "header";
        pub const USER: &str = "user";
        pub const GROUP_DM: &str = "group_dm";
        pub const TEXT_CHANNEL: &str = "text_channel";
        pub const VOICE_CHANNEL: &str = "voice_channel";
        pub const GUILD: &str = "guild";
        pub const VIRTUAL_GUILD: &str = "virtual_guild";
        pub const SETTINGS: &str = "settings";
        pub const LINK: &str = "link";
        pub const ACCOUNT: &str = "account";
        pub const ACCOUNT_CHANNEL: &str = "account_channel";
        pub const ENTRIES: &[(&str, &str)] = &[("HEADER", HEADER), ("USER", USER), ("GROUP_DM", GROUP_DM), ("TEXT_CHANNEL", TEXT_CHANNEL), ("VOICE_CHANNEL", VOICE_CHANNEL), ("GUILD", GUILD), ("VIRTUAL_GUILD", VIRTUAL_GUILD), ("SETTINGS", SETTINGS), ("LINK", LINK), ("ACCOUNT", ACCOUNT), ("ACCOUNT_CHANNEL", ACCOUNT_CHANNEL)];
    }
}

/// `packages/constants/src/RecoveryKeyUtils.ts`
pub mod recovery_key_utils {
    pub const RECOVERY_KEY_BYTE_LENGTH: u32 = 20;
    pub const RECOVERY_KEY_SEPARATOR: &str = "-";
}

/// `packages/constants/src/RegionalMinimumAge.ts`
pub mod regional_minimum_age {
    pub const DEFAULT_MINIMUM_AGE: u32 = 13;
    pub const MAXIMUM_PLAUSIBLE_AGE: u32 = 120;
}

/// `packages/constants/src/SelfAssignableRoleRules.ts`
pub mod self_assignable_role_rules {
    pub mod self_assignable_role_block {
        pub const ELEVATED_PERMISSIONS: &str = "ELEVATED_PERMISSIONS";
        pub const ABOVE_MODERATOR_ROLES: &str = "ABOVE_MODERATOR_ROLES";
        pub const ENTRIES: &[(&str, &str)] = &[("ELEVATED_PERMISSIONS", ELEVATED_PERMISSIONS), ("ABOVE_MODERATOR_ROLES", ABOVE_MODERATOR_ROLES)];
    }
}

/// `packages/constants/src/SmtpConstants.ts`
pub mod smtp_constants {
    pub mod smtp_tls_modes {
        pub const IMPLICIT: &str = "implicit";
        pub const STARTTLS: &str = "starttls";
        pub const OPPORTUNISTIC: &str = "opportunistic";
        pub const NONE: &str = "none";
        pub const ENTRIES: &[(&str, &str)] = &[("IMPLICIT", IMPLICIT), ("STARTTLS", STARTTLS), ("OPPORTUNISTIC", OPPORTUNISTIC), ("NONE", NONE)];
    }
}

/// `packages/constants/src/SsoConstants.ts`
pub mod sso_constants {
    pub const SSO_MOBILE_CALLBACK_URI: &str = "fluxer://auth/sso/callback";
    pub const SSO_MOBILE_STATE_PREFIX: &str = "m.";
}

/// `packages/constants/src/StageConstants.ts`
pub mod stage_constants {
    pub const STAGE_CHANNELS_CLIENT_FEATURE: &str = "stage_channels";
    pub mod stage_limits {
        pub const TOPIC_MIN: u32 = 1;
        pub const TOPIC_MAX: u32 = 120;
        pub const MIN_BITRATE: u32 = 8000;
        pub const MAX_BITRATE: u32 = 64000;
        pub const DEFAULT_BITRATE: u32 = 64000;
        pub const MAX_USER_LIMIT: u32 = 10000;
        pub const MAX_PARTICIPANTS: u32 = 100000;
        pub const DEFAULT_MAX_PARTICIPANTS: u32 = 50000;
        pub const MAX_SPEAKERS: u32 = 50;
        pub const DEFAULT_MAX_VIDEO_USERS: u32 = 300;
        pub const REQUEST_TO_SPEAK_FUTURE_MS: u32 = 604800000;
        pub const SPEAKER_MESSAGE_INTERVAL_MS: u32 = 60000;
        pub const ENTRIES: &[(&str, u32)] = &[("TOPIC_MIN", TOPIC_MIN), ("TOPIC_MAX", TOPIC_MAX), ("MIN_BITRATE", MIN_BITRATE), ("MAX_BITRATE", MAX_BITRATE), ("DEFAULT_BITRATE", DEFAULT_BITRATE), ("MAX_USER_LIMIT", MAX_USER_LIMIT), ("MAX_PARTICIPANTS", MAX_PARTICIPANTS), ("DEFAULT_MAX_PARTICIPANTS", DEFAULT_MAX_PARTICIPANTS), ("MAX_SPEAKERS", MAX_SPEAKERS), ("DEFAULT_MAX_VIDEO_USERS", DEFAULT_MAX_VIDEO_USERS), ("REQUEST_TO_SPEAK_FUTURE_MS", REQUEST_TO_SPEAK_FUTURE_MS), ("SPEAKER_MESSAGE_INTERVAL_MS", SPEAKER_MESSAGE_INTERVAL_MS)];
    }
    pub const STAGE_ROLE_PARTICIPANT_ATTRIBUTE: &str = "fluxer.stage_role";
    pub mod stage_instance_privacy_level {
        pub const PUBLIC: u32 = 1;
        pub const GUILD_ONLY: u32 = 2;
        pub const ENTRIES: &[(&str, u32)] = &[("PUBLIC", PUBLIC), ("GUILD_ONLY", GUILD_ONLY)];
    }
    pub mod stage_instance_remove_reasons {
        pub const DELETE: &str = "delete";
        pub const AUTO: &str = "auto";
        pub const CHANNEL_DELETE: &str = "channel_delete";
        pub const ENTRIES: &[(&str, &str)] = &[("DELETE", DELETE), ("AUTO", AUTO), ("CHANNEL_DELETE", CHANNEL_DELETE)];
    }
    pub mod stage_participant_roles {
        pub const SPEAKER: &str = "speaker";
        pub const AUDIENCE: &str = "audience";
        pub const ENTRIES: &[(&str, &str)] = &[("SPEAKER", SPEAKER), ("AUDIENCE", AUDIENCE)];
    }
    pub mod stage_voice_transitions {
        pub const NONE: &str = "none";
        pub const RAISE: &str = "raise";
        pub const LOWER: &str = "lower";
        pub const INVITE: &str = "invite";
        pub const ACCEPT: &str = "accept";
        pub const DECLINE: &str = "decline";
        pub const DEMOTE: &str = "demote";
        pub const PROMOTE: &str = "promote";
        pub const ENTRIES: &[(&str, &str)] = &[("NONE", NONE), ("RAISE", RAISE), ("LOWER", LOWER), ("INVITE", INVITE), ("ACCEPT", ACCEPT), ("DECLINE", DECLINE), ("DEMOTE", DEMOTE), ("PROMOTE", PROMOTE)];
    }
}

/// `packages/constants/src/StatusConstants.ts`
pub mod status_constants {
    pub mod status_types {
        pub const ONLINE: &str = "online";
        pub const DND: &str = "dnd";
        pub const IDLE: &str = "idle";
        pub const INVISIBLE: &str = "invisible";
        pub const OFFLINE: &str = "offline";
        pub const ENTRIES: &[(&str, &str)] = &[("ONLINE", ONLINE), ("DND", DND), ("IDLE", IDLE), ("INVISIBLE", INVISIBLE), ("OFFLINE", OFFLINE)];
    }
}

/// `packages/constants/src/StreamConstants.ts`
pub mod stream_constants {
    pub const STREAM_AUDIO_PREFS_PRUNE_INTERVAL_MS: u32 = 600000;
    pub const STREAM_AUDIO_PREFS_TOUCH_INTERVAL_MS: u32 = 900000;
    pub const STREAM_AUDIO_PREFS_TTL_MS: u32 = 21600000;
    pub const STREAM_PREVIEW_CONTENT_TYPE_JPEG: &str = "image/jpeg";
    pub const STREAM_PREVIEW_DIMENSION_SCALE_STEP: f64 = 0.8;
    pub const STREAM_PREVIEW_ENCODE_ATTEMPTS: u32 = 6;
    pub const STREAM_PREVIEW_INITIAL_UPLOAD_INTERVAL_MS: u32 = 1000;
    pub const STREAM_PREVIEW_INITIAL_UPLOAD_MAX_ATTEMPTS: u32 = 10;
    pub const STREAM_PREVIEW_JPEG_QUALITY_MIN: f64 = 0.4;
    pub const STREAM_PREVIEW_JPEG_QUALITY_START: f64 = 0.7;
    pub const STREAM_PREVIEW_JPEG_QUALITY_STEP: f64 = 0.15;
    pub const STREAM_PREVIEW_MAX_BYTES: u32 = 1000000;
    pub const STREAM_PREVIEW_MAX_DIMENSION_PX: u32 = 640;
    pub const STREAM_PREVIEW_MIN_DIMENSION_PX: u32 = 160;
    pub const STREAM_PREVIEW_REFRESH_INTERVAL_MS: u32 = 60000;
    pub const STREAM_PREVIEW_UPLOAD_INTERVAL_MS: u32 = 240000;
    pub const STREAM_PREVIEW_UPLOAD_JITTER_MS: u32 = 60000;
}

/// `packages/constants/src/ThreadConstants.ts`
pub mod thread_constants {
    pub const CHANNEL_OVERRIDE_FLAG_MASK: u32 = 24576;
    pub mod channel_flags {
        pub const PINNED: u32 = 2;
        pub const REQUIRE_TAG: u32 = 16;
        pub const HIDE_MEDIA_DOWNLOAD_OPTIONS: u32 = 32768;
        pub const ENTRIES: &[(&str, u32)] = &[("PINNED", PINNED), ("REQUIRE_TAG", REQUIRE_TAG), ("HIDE_MEDIA_DOWNLOAD_OPTIONS", HIDE_MEDIA_DOWNLOAD_OPTIONS)];
    }
    pub mod channel_override_flags {
        pub const NEW_FORUM_THREADS_OFF: u32 = 8192;
        pub const NEW_FORUM_THREADS_ON: u32 = 16384;
        pub const ENTRIES: &[(&str, u32)] = &[("NEW_FORUM_THREADS_OFF", NEW_FORUM_THREADS_OFF), ("NEW_FORUM_THREADS_ON", NEW_FORUM_THREADS_ON)];
    }
    pub const DEFAULT_THREAD_AUTO_ARCHIVE_DURATION: u32 = 4320;
    pub const FORUM_TAG_NAME_MAX_LENGTH: u32 = 50;
    pub const FORUM_TOPIC_MAX_LENGTH: u32 = 4096;
    pub const FORUM_UNREADS_MAX_THREADS: u32 = 40;
    pub const FORUM_UNREAD_COUNT_CAP: u32 = 25;
    pub mod forum_layout_types {
        pub const DEFAULT: u32 = 0;
        pub const LIST: u32 = 1;
        pub const GRID: u32 = 2;
        pub const ENTRIES: &[(&str, u32)] = &[("DEFAULT", DEFAULT), ("LIST", LIST), ("GRID", GRID)];
    }
    pub mod forum_sort_order_types {
        pub const LATEST_ACTIVITY: u32 = 0;
        pub const CREATION_TIME: u32 = 1;
        pub const ENTRIES: &[(&str, u32)] = &[("LATEST_ACTIVITY", LATEST_ACTIVITY), ("CREATION_TIME", CREATION_TIME)];
    }
    pub mod forum_tag_settings {
        pub const MATCH_SOME: &str = "match_some";
        pub const MATCH_ALL: &str = "match_all";
        pub const ENTRIES: &[(&str, &str)] = &[("MATCH_SOME", MATCH_SOME), ("MATCH_ALL", MATCH_ALL)];
    }
    pub const MAX_ACTIVE_THREADS_PER_GUILD: u32 = 1000;
    pub const MAX_APPLIED_TAGS_PER_THREAD: u32 = 5;
    pub const MAX_FORUM_TAGS_PER_CHANNEL: u32 = 20;
    pub const MAX_PINNED_THREADS_PER_FORUM: u32 = 1;
    pub const MAX_ROLE_MENTION_THREAD_ADDS: u32 = 250;
    pub const MAX_THREAD_ARCHIVES_PER_SWEEP_TICK: u32 = 200;
    pub const MAX_THREAD_MEMBERS: u32 = 1000;
    pub const POST_DATA_MAX_IDS: u32 = 100;
    pub const PUBLIC_THREAD_CHANNEL_TYPES: &[u32] = &[10, 11];
    pub mod read_state_flags {
        pub const IS_GUILD_CHANNEL: u32 = 1;
        pub const IS_THREAD: u32 = 2;
        pub const ENTRIES: &[(&str, u32)] = &[("IS_GUILD_CHANNEL", IS_GUILD_CHANNEL), ("IS_THREAD", IS_THREAD)];
    }
    pub const SEARCH_INDEX_ENQUEUE_MAX: u32 = 50;
    pub mod server_message_flags {
        pub const HAS_THREAD: u32 = 32;
        pub const FAILED_TO_MENTION_SOME_ROLES_IN_THREAD: u32 = 256;
        pub const ENTRIES: &[(&str, u32)] = &[("HAS_THREAD", HAS_THREAD), ("FAILED_TO_MENTION_SOME_ROLES_IN_THREAD", FAILED_TO_MENTION_SOME_ROLES_IN_THREAD)];
    }
    pub const TEXT_THREAD_PARENT_CHANNEL_TYPES: &[u32] = &[0, 5];
    pub const THREAD_ARCHIVED_LIST_DEFAULT_LIMIT: u32 = 50;
    pub const THREAD_ARCHIVED_LIST_MAX_LIMIT: u32 = 100;
    pub const THREAD_ARCHIVED_LIST_MIN_LIMIT: u32 = 2;
    pub const THREAD_AUTO_ARCHIVE_DURATIONS: &[u32] = &[60, 1440, 4320, 10080];
    pub const THREAD_CHANNEL_TYPES: &[u32] = &[10, 11, 12];
    pub const THREAD_FEATURE_CHANNEL_TYPES: &[u32] = &[10, 11, 12, 15, 16];
    pub const THREAD_MEMBER_COUNT_DISPLAY_CAP: u32 = 50;
    pub const THREAD_MEMBER_IDS_PREVIEW_SIZE: u32 = 8;
    pub const THREAD_MESSAGE_FLAG_MASK: u32 = 288;
    pub const THREAD_NAME_MAX_LENGTH: u32 = 100;
    pub const THREAD_NAME_MIN_LENGTH: u32 = 1;
    pub const THREAD_ONLY_CHANNEL_TYPES: &[u32] = &[15, 16];
    pub const THREAD_PARENT_CHANNEL_TYPES: &[u32] = &[0, 5, 15, 16];
    pub const THREAD_RATE_LIMIT_PER_USER_MAX: u32 = 21600;
    pub const THREAD_SCOPE_MAX: u32 = 5000;
    pub const THREAD_SEARCH_MAX_LIMIT: u32 = 25;
    pub const THREAD_SEARCH_MAX_OFFSET: u32 = 9975;
    pub const THREAD_SEARCH_MAX_TAGS: u32 = 20;
    pub const THREAD_SEARCH_MIN_LIMIT: u32 = 1;
    pub const THREAD_SEARCH_NAME_MAX_LENGTH: u32 = 100;
    pub mod thread_member_flags {
        pub const HAS_INTERACTED: u32 = 1;
        pub const ALL_MESSAGES: u32 = 2;
        pub const ONLY_MENTIONS: u32 = 4;
        pub const NO_MESSAGES: u32 = 8;
        pub const ENTRIES: &[(&str, u32)] = &[("HAS_INTERACTED", HAS_INTERACTED), ("ALL_MESSAGES", ALL_MESSAGES), ("ONLY_MENTIONS", ONLY_MENTIONS), ("NO_MESSAGES", NO_MESSAGES)];
    }
    pub const WEBHOOK_CHANNEL_TYPES: &[u32] = &[0, 2, 5, 13, 15, 16];
}

/// `packages/constants/src/ThreadPermissionUtils.ts`
pub mod thread_permission_utils {
    pub const DEFAULT_THREAD_PERMISSIONS: u64 = 377957122048;
    pub const THREAD_AWARE_ALL_PERMISSIONS: u64 = 142436772838113279;
    pub const THREAD_PERMISSIONS: u64 = 395136991232;
    pub mod thread_permission_flags {
        pub const MANAGE_THREADS: u64 = 17179869184;
        pub const CREATE_PUBLIC_THREADS: u64 = 34359738368;
        pub const CREATE_PRIVATE_THREADS: u64 = 68719476736;
        pub const SEND_MESSAGES_IN_THREADS: u64 = 274877906944;
        pub const ENTRIES: &[(&str, u64)] = &[("MANAGE_THREADS", MANAGE_THREADS), ("CREATE_PUBLIC_THREADS", CREATE_PUBLIC_THREADS), ("CREATE_PRIVATE_THREADS", CREATE_PRIVATE_THREADS), ("SEND_MESSAGES_IN_THREADS", SEND_MESSAGES_IN_THREADS)];
    }
}

/// `packages/constants/src/Timeouts.ts`
pub mod timeouts {
    pub const DEFAULT_KV_TIMEOUT_MS: u32 = 5000;
    pub const KV_BULK_COMMAND_TIMEOUT_MS: u32 = 5000;
    pub const KV_COMMAND_TIMEOUT_MS: u32 = 1000;
    pub const SEARCH_MAINTENANCE_TIMEOUT_MS: u32 = 30000;
    pub const SEARCH_QUERY_TIMEOUT_MS: u32 = 8000;
    pub const SEARCH_WRITE_TIMEOUT_MS: u32 = 3000;
}

/// `packages/constants/src/UserConstants.ts`
pub mod user_constants {
    pub const DEFAULT_GUILD_FOLDER_ICON: &str = "folder";
    pub const DELETED_USER_DISCRIMINATOR: u32 = 0;
    pub const DELETED_USER_GLOBAL_NAME: &str = "Deleted User";
    pub const DELETED_USER_ID: u64 = 1;
    pub const DELETED_USER_USERNAME: &str = "DeletedUser";
    pub mod friend_source_flags {
        pub const MUTUAL_FRIENDS: u32 = 1;
        pub const MUTUAL_GUILDS: u32 = 2;
        pub const NO_RELATION: u32 = 4;
        pub const ENTRIES: &[(&str, u32)] = &[("MUTUAL_FRIENDS", MUTUAL_FRIENDS), ("MUTUAL_GUILDS", MUTUAL_GUILDS), ("NO_RELATION", NO_RELATION)];
    }
    pub mod friend_source_flags_descriptions {
        pub const MUTUAL_FRIENDS: &str = "Allow friend requests from users who share mutual friends";
        pub const MUTUAL_GUILDS: &str = "Allow friend requests from users in mutual guilds";
        pub const NO_RELATION: &str = "Allow friend requests from users with no existing relation";
        pub const ENTRIES: &[(&str, &str)] = &[("MUTUAL_FRIENDS", MUTUAL_FRIENDS), ("MUTUAL_GUILDS", MUTUAL_GUILDS), ("NO_RELATION", NO_RELATION)];
    }
    pub mod group_dm_add_permission_flags {
        pub const FRIENDS_OF_FRIENDS: u32 = 1;
        pub const GUILD_MEMBERS: u32 = 2;
        pub const EVERYONE: u32 = 4;
        pub const FRIENDS_ONLY: u32 = 8;
        pub const NOBODY: u32 = 16;
        pub const ENTRIES: &[(&str, u32)] = &[("FRIENDS_OF_FRIENDS", FRIENDS_OF_FRIENDS), ("GUILD_MEMBERS", GUILD_MEMBERS), ("EVERYONE", EVERYONE), ("FRIENDS_ONLY", FRIENDS_ONLY), ("NOBODY", NOBODY)];
    }
    pub mod group_dm_add_permission_flags_descriptions {
        pub const FRIENDS_OF_FRIENDS: &str = "Allow friends of friends to add user to group DMs";
        pub const GUILD_MEMBERS: &str = "Allow guild members to add user to group DMs";
        pub const EVERYONE: &str = "Allow everyone to add user to group DMs";
        pub const FRIENDS_ONLY: &str = "Allow only friends to add user to group DMs";
        pub const NOBODY: &str = "Block everyone from adding user to group DMs";
        pub const ENTRIES: &[(&str, &str)] = &[("FRIENDS_OF_FRIENDS", FRIENDS_OF_FRIENDS), ("GUILD_MEMBERS", GUILD_MEMBERS), ("EVERYONE", EVERYONE), ("FRIENDS_ONLY", FRIENDS_ONLY), ("NOBODY", NOBODY)];
    }
    pub mod guild_folder_flags {
        pub const SHOW_ICON_WHEN_COLLAPSED: u32 = 1;
        pub const ENTRIES: &[(&str, u32)] = &[("SHOW_ICON_WHEN_COLLAPSED", SHOW_ICON_WHEN_COLLAPSED)];
    }
    pub mod guild_folder_flags_descriptions {
        pub const SHOW_ICON_WHEN_COLLAPSED: &str = "Show the selected icon instead of guild previews when the folder is collapsed";
        pub const ENTRIES: &[(&str, &str)] = &[("SHOW_ICON_WHEN_COLLAPSED", SHOW_ICON_WHEN_COLLAPSED)];
    }
    pub mod guild_folder_icons {
        pub const FOLDER: &str = "folder";
        pub const STAR: &str = "star";
        pub const HEART: &str = "heart";
        pub const BOOKMARK: &str = "bookmark";
        pub const GAME_CONTROLLER: &str = "game_controller";
        pub const SHIELD: &str = "shield";
        pub const MUSIC_NOTE: &str = "music_note";
        pub const ENTRIES: &[(&str, &str)] = &[("FOLDER", FOLDER), ("STAR", STAR), ("HEART", HEART), ("BOOKMARK", BOOKMARK), ("GAME_CONTROLLER", GAME_CONTROLLER), ("SHIELD", SHIELD), ("MUSIC_NOTE", MUSIC_NOTE)];
    }
    pub mod incoming_call_flags {
        pub const FRIENDS_OF_FRIENDS: u32 = 1;
        pub const GUILD_MEMBERS: u32 = 2;
        pub const EVERYONE: u32 = 4;
        pub const FRIENDS_ONLY: u32 = 8;
        pub const NOBODY: u32 = 16;
        pub const SILENT_EVERYONE: u32 = 32;
        pub const ENTRIES: &[(&str, u32)] = &[("FRIENDS_OF_FRIENDS", FRIENDS_OF_FRIENDS), ("GUILD_MEMBERS", GUILD_MEMBERS), ("EVERYONE", EVERYONE), ("FRIENDS_ONLY", FRIENDS_ONLY), ("NOBODY", NOBODY), ("SILENT_EVERYONE", SILENT_EVERYONE)];
    }
    pub mod incoming_call_flags_descriptions {
        pub const FRIENDS_OF_FRIENDS: &str = "Allow incoming calls from friends of friends";
        pub const GUILD_MEMBERS: &str = "Allow incoming calls from guild members";
        pub const EVERYONE: &str = "Allow incoming calls from everyone";
        pub const FRIENDS_ONLY: &str = "Allow incoming calls only from friends";
        pub const NOBODY: &str = "Block all incoming calls";
        pub const SILENT_EVERYONE: &str = "Allow calls from everyone but receive them silently";
        pub const ENTRIES: &[(&str, &str)] = &[("FRIENDS_OF_FRIENDS", FRIENDS_OF_FRIENDS), ("GUILD_MEMBERS", GUILD_MEMBERS), ("EVERYONE", EVERYONE), ("FRIENDS_ONLY", FRIENDS_ONLY), ("NOBODY", NOBODY), ("SILENT_EVERYONE", SILENT_EVERYONE)];
    }
    pub mod mention_reply_preferences {
        pub const NO_PREFERENCE: u32 = 0;
        pub const PREFER_MENTION: u32 = 1;
        pub const PREFER_NO_MENTION: u32 = 2;
        pub const ENTRIES: &[(&str, u32)] = &[("NO_PREFERENCE", NO_PREFERENCE), ("PREFER_MENTION", PREFER_MENTION), ("PREFER_NO_MENTION", PREFER_NO_MENTION)];
    }
    pub mod mention_reply_preferences_descriptions {
        pub const NO_PREFERENCE: &str = "Respect the sender intent on each reply, with no warning when toggling the @ mention. On a guild member, inherits the value from the user-level preference.";
        pub const PREFER_MENTION: &str = "Default replies to @mention this user, and warn the sender when they disable the mention";
        pub const PREFER_NO_MENTION: &str = "Default replies to omit the @mention for this user, and warn the sender when they enable it";
        pub const ENTRIES: &[(&str, &str)] = &[("NO_PREFERENCE", NO_PREFERENCE), ("PREFER_MENTION", PREFER_MENTION), ("PREFER_NO_MENTION", PREFER_NO_MENTION)];
    }
    pub const PREMIUM_GRACE_PERIOD_DAYS: u32 = 3;
    pub mod premium_payment_recovery_grace_days {
        pub const MONTHLY: u32 = 7;
        pub const YEARLY: u32 = 14;
        pub const ENTRIES: &[(&str, u32)] = &[("monthly", MONTHLY), ("yearly", YEARLY)];
    }
    pub const PUBLIC_USER_FLAGS: u64 = 125;
    pub mod premium_flags {
        pub const DISCRIMINATOR: u32 = 1;
        pub const BADGE_MASKED: u32 = 4;
        pub const BADGE_TIMESTAMP_HIDDEN: u32 = 8;
        pub const PERKS_SANITIZED: u32 = 32;
        pub const PURCHASE_DISABLED: u32 = 64;
        pub const ENABLED_OVERRIDE: u32 = 128;
        pub const PERKS_DISABLED: u32 = 256;
        pub const OPERATOR_PASS_BADGE_TIMESTAMP_HIDDEN: u32 = 2048;
        pub const OPERATOR_PASS_BADGE_COUNT_HIDDEN: u32 = 4096;
        pub const OPERATORS_CHANNEL_HIDDEN: u32 = 8192;
        pub const PURCHASE_HELD: u32 = 16384;
        pub const ENTRIES: &[(&str, u32)] = &[("DISCRIMINATOR", DISCRIMINATOR), ("BADGE_MASKED", BADGE_MASKED), ("BADGE_TIMESTAMP_HIDDEN", BADGE_TIMESTAMP_HIDDEN), ("PERKS_SANITIZED", PERKS_SANITIZED), ("PURCHASE_DISABLED", PURCHASE_DISABLED), ("ENABLED_OVERRIDE", ENABLED_OVERRIDE), ("PERKS_DISABLED", PERKS_DISABLED), ("OPERATOR_PASS_BADGE_TIMESTAMP_HIDDEN", OPERATOR_PASS_BADGE_TIMESTAMP_HIDDEN), ("OPERATOR_PASS_BADGE_COUNT_HIDDEN", OPERATOR_PASS_BADGE_COUNT_HIDDEN), ("OPERATORS_CHANNEL_HIDDEN", OPERATORS_CHANNEL_HIDDEN), ("PURCHASE_HELD", PURCHASE_HELD)];
    }
    pub mod premium_flags_descriptions {
        pub const DISCRIMINATOR: &str = "User has a premium discriminator";
        pub const BADGE_MASKED: &str = "User has masked their premium badge";
        pub const BADGE_TIMESTAMP_HIDDEN: &str = "User has hidden their premium badge timestamp";
        pub const PERKS_SANITIZED: &str = "User premium perks are sanitized";
        pub const PURCHASE_DISABLED: &str = "Premium purchase is disabled for this user";
        pub const ENABLED_OVERRIDE: &str = "Premium status is enabled via override";
        pub const PERKS_DISABLED: &str = "User has temporarily disabled premium perks";
        pub const OPERATOR_PASS_BADGE_TIMESTAMP_HIDDEN: &str = "User has hidden when they first got the Operator Pass";
        pub const OPERATOR_PASS_BADGE_COUNT_HIDDEN: &str = "User has hidden how many Operator Passes they hold";
        pub const OPERATORS_CHANNEL_HIDDEN: &str = "User turned off the Fluxer Labs roles that open #operators";
        pub const PURCHASE_HELD: &str = "Purchases are held while a payment of this user is disputed";
        pub const ENTRIES: &[(&str, &str)] = &[("DISCRIMINATOR", DISCRIMINATOR), ("BADGE_MASKED", BADGE_MASKED), ("BADGE_TIMESTAMP_HIDDEN", BADGE_TIMESTAMP_HIDDEN), ("PERKS_SANITIZED", PERKS_SANITIZED), ("PURCHASE_DISABLED", PURCHASE_DISABLED), ("ENABLED_OVERRIDE", ENABLED_OVERRIDE), ("PERKS_DISABLED", PERKS_DISABLED), ("OPERATOR_PASS_BADGE_TIMESTAMP_HIDDEN", OPERATOR_PASS_BADGE_TIMESTAMP_HIDDEN), ("OPERATOR_PASS_BADGE_COUNT_HIDDEN", OPERATOR_PASS_BADGE_COUNT_HIDDEN), ("OPERATORS_CHANNEL_HIDDEN", OPERATORS_CHANNEL_HIDDEN), ("PURCHASE_HELD", PURCHASE_HELD)];
    }
    pub mod profile_field_privacy_flags {
        pub const EVERYONE: u32 = 1;
        pub const FRIENDS: u32 = 2;
        pub const MUTUAL_GUILDS: u32 = 4;
        pub const ENTRIES: &[(&str, u32)] = &[("EVERYONE", EVERYONE), ("FRIENDS", FRIENDS), ("MUTUAL_GUILDS", MUTUAL_GUILDS)];
    }
    pub mod profile_field_privacy_flags_descriptions {
        pub const EVERYONE: &str = "Allow anyone who can view the full profile to see this profile field";
        pub const FRIENDS: &str = "Allow friends to see this profile field";
        pub const MUTUAL_GUILDS: &str = "Allow members from mutual guilds to see this profile field";
        pub const ENTRIES: &[(&str, &str)] = &[("EVERYONE", EVERYONE), ("FRIENDS", FRIENDS), ("MUTUAL_GUILDS", MUTUAL_GUILDS)];
    }
    pub mod profile_privacy_levels {
        pub const ALL_GUILDS: u32 = 0;
        pub const SMALL_GUILDS_ONLY: u32 = 1;
        pub const FRIENDS_ONLY: u32 = 2;
        pub const ENTRIES: &[(&str, u32)] = &[("ALL_GUILDS", ALL_GUILDS), ("SMALL_GUILDS_ONLY", SMALL_GUILDS_ONLY), ("FRIENDS_ONLY", FRIENDS_ONLY)];
    }
    pub mod profile_privacy_levels_descriptions {
        pub const ALL_GUILDS: &str = "Profile visible to friends and members of any shared guild";
        pub const SMALL_GUILDS_ONLY: &str = "Profile visible to friends and members of shared guilds with at most 200 members";
        pub const FRIENDS_ONLY: &str = "Profile visible only to friends";
        pub const ENTRIES: &[(&str, &str)] = &[("ALL_GUILDS", ALL_GUILDS), ("SMALL_GUILDS_ONLY", SMALL_GUILDS_ONLY), ("FRIENDS_ONLY", FRIENDS_ONLY)];
    }
    pub mod public_user_flags {
        pub const STAFF: u32 = 1;
        pub const PARTNER: u32 = 4;
        pub const BUG_HUNTER: u32 = 8;
        pub const FRIENDLY_BOT: u32 = 16;
        pub const FRIENDLY_BOT_MANUAL_APPROVAL: u32 = 32;
        pub const SPAMMER: u32 = 64;
        pub const ENTRIES: &[(&str, u32)] = &[("STAFF", STAFF), ("PARTNER", PARTNER), ("BUG_HUNTER", BUG_HUNTER), ("FRIENDLY_BOT", FRIENDLY_BOT), ("FRIENDLY_BOT_MANUAL_APPROVAL", FRIENDLY_BOT_MANUAL_APPROVAL), ("SPAMMER", SPAMMER)];
    }
    pub mod public_user_flags_descriptions {
        pub const STAFF: &str = "User is a staff member";
        pub const PARTNER: &str = "User is a partner";
        pub const BUG_HUNTER: &str = "User is a bug hunter";
        pub const FRIENDLY_BOT: &str = "Bot accepts friend requests from users";
        pub const FRIENDLY_BOT_MANUAL_APPROVAL: &str = "Bot requires manual approval for friend requests";
        pub const SPAMMER: &str = "User is flagged as a spammer";
        pub const ENTRIES: &[(&str, &str)] = &[("STAFF", STAFF), ("PARTNER", PARTNER), ("BUG_HUNTER", BUG_HUNTER), ("FRIENDLY_BOT", FRIENDLY_BOT), ("FRIENDLY_BOT_MANUAL_APPROVAL", FRIENDLY_BOT_MANUAL_APPROVAL), ("SPAMMER", SPAMMER)];
    }
    pub mod relationship_types {
        pub const FRIEND: u32 = 1;
        pub const BLOCKED: u32 = 2;
        pub const INCOMING_REQUEST: u32 = 3;
        pub const OUTGOING_REQUEST: u32 = 4;
        pub const ENTRIES: &[(&str, u32)] = &[("FRIEND", FRIEND), ("BLOCKED", BLOCKED), ("INCOMING_REQUEST", INCOMING_REQUEST), ("OUTGOING_REQUEST", OUTGOING_REQUEST)];
    }
    pub mod relationship_types_descriptions {
        pub const FRIEND: &str = "User is a friend";
        pub const BLOCKED: &str = "User is blocked";
        pub const INCOMING_REQUEST: &str = "Pending incoming friend request";
        pub const OUTGOING_REQUEST: &str = "Pending outgoing friend request";
        pub const ENTRIES: &[(&str, &str)] = &[("FRIEND", FRIEND), ("BLOCKED", BLOCKED), ("INCOMING_REQUEST", INCOMING_REQUEST), ("OUTGOING_REQUEST", OUTGOING_REQUEST)];
    }
    pub mod render_spoilers {
        pub const ALWAYS: u32 = 0;
        pub const ON_CLICK: u32 = 1;
        pub const IF_MODERATOR: u32 = 2;
        pub const ENTRIES: &[(&str, u32)] = &[("ALWAYS", ALWAYS), ("ON_CLICK", ON_CLICK), ("IF_MODERATOR", IF_MODERATOR)];
    }
    pub mod render_spoilers_descriptions {
        pub const ALWAYS: &str = "Always reveal spoiler content";
        pub const ON_CLICK: &str = "Reveal spoiler content on click";
        pub const IF_MODERATOR: &str = "Reveal spoiler content if moderator";
        pub const ENTRIES: &[(&str, &str)] = &[("ALWAYS", ALWAYS), ("ON_CLICK", ON_CLICK), ("IF_MODERATOR", IF_MODERATOR)];
    }
    pub const SMALL_GUILD_MEMBER_THRESHOLD: u32 = 200;
    pub mod sensitive_media_filter_level {
        pub const SHOW: u32 = 0;
        pub const BLUR: u32 = 1;
        pub const BLOCK: u32 = 2;
        pub const ENTRIES: &[(&str, u32)] = &[("SHOW", SHOW), ("BLUR", BLUR), ("BLOCK", BLOCK)];
    }
    pub mod sensitive_media_filter_level_descriptions {
        pub const SHOW: &str = "Show sensitive media without any filter";
        pub const BLUR: &str = "Blur sensitive media until manually revealed";
        pub const BLOCK: &str = "Completely hide sensitive media";
        pub const ENTRIES: &[(&str, &str)] = &[("SHOW", SHOW), ("BLUR", BLUR), ("BLOCK", BLOCK)];
    }
    pub mod sticker_animation_options {
        pub const ALWAYS_ANIMATE: u32 = 0;
        pub const ANIMATE_ON_INTERACTION: u32 = 1;
        pub const NEVER_ANIMATE: u32 = 2;
        pub const ENTRIES: &[(&str, u32)] = &[("ALWAYS_ANIMATE", ALWAYS_ANIMATE), ("ANIMATE_ON_INTERACTION", ANIMATE_ON_INTERACTION), ("NEVER_ANIMATE", NEVER_ANIMATE)];
    }
    pub mod sticker_animation_options_descriptions {
        pub const ALWAYS_ANIMATE: &str = "Always animate stickers";
        pub const ANIMATE_ON_INTERACTION: &str = "Animate stickers on hover/interaction";
        pub const NEVER_ANIMATE: &str = "Never animate stickers";
        pub const ENTRIES: &[(&str, &str)] = &[("ALWAYS_ANIMATE", ALWAYS_ANIMATE), ("ANIMATE_ON_INTERACTION", ANIMATE_ON_INTERACTION), ("NEVER_ANIMATE", NEVER_ANIMATE)];
    }
    pub mod theme_types {
        pub const DARK: &str = "dark";
        pub const DARK_LEGACY: &str = "dark_legacy";
        pub const COAL: &str = "coal";
        pub const LIGHT: &str = "light";
        pub const SYSTEM: &str = "system";
        pub const ENTRIES: &[(&str, &str)] = &[("DARK", DARK), ("DARK_LEGACY", DARK_LEGACY), ("COAL", COAL), ("LIGHT", LIGHT), ("SYSTEM", SYSTEM)];
    }
    pub mod time_format_types {
        pub const AUTO: u32 = 0;
        pub const TWELVE_HOUR: u32 = 1;
        pub const TWENTY_FOUR_HOUR: u32 = 2;
        pub const ENTRIES: &[(&str, u32)] = &[("AUTO", AUTO), ("TWELVE_HOUR", TWELVE_HOUR), ("TWENTY_FOUR_HOUR", TWENTY_FOUR_HOUR)];
    }
    pub mod time_format_types_descriptions {
        pub const AUTO: &str = "Automatically detect time format based on locale";
        pub const TWELVE_HOUR: &str = "Use 12-hour time format (AM/PM)";
        pub const TWENTY_FOUR_HOUR: &str = "Use 24-hour time format";
        pub const ENTRIES: &[(&str, &str)] = &[("AUTO", AUTO), ("TWELVE_HOUR", TWELVE_HOUR), ("TWENTY_FOUR_HOUR", TWENTY_FOUR_HOUR)];
    }
    pub mod timestamp_format_types {
        pub const AUTO: u32 = 0;
        pub const ISO_8601: u32 = 1;
        pub const DAY_MONTH_YEAR: u32 = 2;
        pub const MONTH_DAY_YEAR: u32 = 3;
        pub const ENTRIES: &[(&str, u32)] = &[("AUTO", AUTO), ("ISO_8601", ISO_8601), ("DAY_MONTH_YEAR", DAY_MONTH_YEAR), ("MONTH_DAY_YEAR", MONTH_DAY_YEAR)];
    }
    pub mod timestamp_format_types_descriptions {
        pub const AUTO: &str = "Write dates the way the regional format does";
        pub const ISO_8601: &str = "Write dates as year-month-day, such as 2026-11-06 21:23";
        pub const DAY_MONTH_YEAR: &str = "Write dates as day/month/year, such as 06/11/2026";
        pub const MONTH_DAY_YEAR: &str = "Write dates as month/day/year, such as 11/06/2026";
        pub const ENTRIES: &[(&str, &str)] = &[("AUTO", AUTO), ("ISO_8601", ISO_8601), ("DAY_MONTH_YEAR", DAY_MONTH_YEAR), ("MONTH_DAY_YEAR", MONTH_DAY_YEAR)];
    }
    pub const UNCATEGORIZED_FOLDER_ID: i64 = -1;
    pub mod user_authenticator_types {
        pub const TOTP: u32 = 0;
        pub const WEBAUTHN: u32 = 2;
        pub const ENTRIES: &[(&str, u32)] = &[("TOTP", TOTP), ("WEBAUTHN", WEBAUTHN)];
    }
    pub mod user_authenticator_types_descriptions {
        pub const TOTP: &str = "Time-based one-time password authenticator";
        pub const WEBAUTHN: &str = "WebAuthn authenticator";
        pub const ENTRIES: &[(&str, &str)] = &[("TOTP", TOTP), ("WEBAUTHN", WEBAUTHN)];
    }
    pub mod user_explicit_content_filter_types {
        pub const DISABLED: u32 = 0;
        pub const NON_FRIENDS: u32 = 1;
        pub const FRIENDS_AND_NON_FRIENDS: u32 = 2;
        pub const ENTRIES: &[(&str, u32)] = &[("DISABLED", DISABLED), ("NON_FRIENDS", NON_FRIENDS), ("FRIENDS_AND_NON_FRIENDS", FRIENDS_AND_NON_FRIENDS)];
    }
    pub mod user_flags {
        pub const STAFF: u64 = 1;
        pub const PARTNER: u64 = 4;
        pub const BUG_HUNTER: u64 = 8;
        pub const HIGH_GLOBAL_RATE_LIMIT: u64 = 8589934592;
        pub const FRIENDLY_BOT: u64 = 16;
        pub const FRIENDLY_BOT_MANUAL_APPROVAL: u64 = 32;
        pub const SPAMMER: u64 = 64;
        pub const PROFILE_HIDDEN: u64 = 128;
        pub const DELETED: u64 = 17179869184;
        pub const SELF_DELETED: u64 = 68719476736;
        pub const DISABLED: u64 = 274877906944;
        pub const HAS_SESSION_STARTED: u64 = 549755813888;
        pub const RATE_LIMIT_BYPASS: u64 = 140737488355328;
        pub const REPORT_BANNED: u64 = 281474976710656;
        pub const VERIFIED_NOT_UNDERAGE: u64 = 562949953421312;
        pub const ACCOUNT_LIMITED: u64 = 1125899906842624;
        pub const HAS_DISMISSED_PREMIUM_ONBOARDING: u64 = 2251799813685248;
        pub const APP_STORE_REVIEWER: u64 = 9007199254740992;
        pub const SUPPRESS_UNPRIVILEGED_MENTIONS: u64 = 18014398509481984;
        pub const MATURE_CONTENT_UNLOCKED: u64 = 1152921504606846976;
        pub const LEGAL_HOLD: u64 = 2305843009213693952;
        pub const LIMIT_EXEMPT: u64 = 4611686018427387904;
        pub const ENTRIES: &[(&str, u64)] = &[("STAFF", STAFF), ("PARTNER", PARTNER), ("BUG_HUNTER", BUG_HUNTER), ("HIGH_GLOBAL_RATE_LIMIT", HIGH_GLOBAL_RATE_LIMIT), ("FRIENDLY_BOT", FRIENDLY_BOT), ("FRIENDLY_BOT_MANUAL_APPROVAL", FRIENDLY_BOT_MANUAL_APPROVAL), ("SPAMMER", SPAMMER), ("PROFILE_HIDDEN", PROFILE_HIDDEN), ("DELETED", DELETED), ("SELF_DELETED", SELF_DELETED), ("DISABLED", DISABLED), ("HAS_SESSION_STARTED", HAS_SESSION_STARTED), ("RATE_LIMIT_BYPASS", RATE_LIMIT_BYPASS), ("REPORT_BANNED", REPORT_BANNED), ("VERIFIED_NOT_UNDERAGE", VERIFIED_NOT_UNDERAGE), ("ACCOUNT_LIMITED", ACCOUNT_LIMITED), ("HAS_DISMISSED_PREMIUM_ONBOARDING", HAS_DISMISSED_PREMIUM_ONBOARDING), ("APP_STORE_REVIEWER", APP_STORE_REVIEWER), ("SUPPRESS_UNPRIVILEGED_MENTIONS", SUPPRESS_UNPRIVILEGED_MENTIONS), ("MATURE_CONTENT_UNLOCKED", MATURE_CONTENT_UNLOCKED), ("LEGAL_HOLD", LEGAL_HOLD), ("LIMIT_EXEMPT", LIMIT_EXEMPT)];
    }
    pub mod user_flags_descriptions {
        pub const STAFF: &str = "User is a staff member";
        pub const PARTNER: &str = "User is a partner";
        pub const BUG_HUNTER: &str = "User is a bug hunter";
        pub const HIGH_GLOBAL_RATE_LIMIT: &str = "User has elevated global rate limits";
        pub const FRIENDLY_BOT: &str = "Bot accepts friend requests from users";
        pub const FRIENDLY_BOT_MANUAL_APPROVAL: &str = "Bot requires manual approval for friend requests";
        pub const SPAMMER: &str = "User is flagged as a spammer";
        pub const PROFILE_HIDDEN: &str = "User profile details are hidden from other users";
        pub const DELETED: &str = "User account has been deleted";
        pub const SELF_DELETED: &str = "User account was self-deleted";
        pub const DISABLED: &str = "User account is disabled";
        pub const HAS_SESSION_STARTED: &str = "User has started a session";
        pub const RATE_LIMIT_BYPASS: &str = "User can bypass rate limits";
        pub const REPORT_BANNED: &str = "User is banned from reporting";
        pub const VERIFIED_NOT_UNDERAGE: &str = "Marks an account as not under the minimum age. Only staff can set it";
        pub const ACCOUNT_LIMITED: &str = "User account is limited";
        pub const HAS_DISMISSED_PREMIUM_ONBOARDING: &str = "User has dismissed premium onboarding";
        pub const APP_STORE_REVIEWER: &str = "User is an app store reviewer";
        pub const SUPPRESS_UNPRIVILEGED_MENTIONS: &str = "Direct mentions and reply mentions of the user from accounts that are not staff or bots do not notify them";
        pub const MATURE_CONTENT_UNLOCKED: &str = "User can see mature content in regions where a date of birth is not enough. Staff can set it, and accounts that already had mature content unlocked before keep it";
        pub const LEGAL_HOLD: &str = "Records about the account are kept past their normal retention periods while a legal hold is in place";
        pub const LIMIT_EXEMPT: &str = "User is permanently exempt from account limitation";
        pub const ENTRIES: &[(&str, &str)] = &[("STAFF", STAFF), ("PARTNER", PARTNER), ("BUG_HUNTER", BUG_HUNTER), ("HIGH_GLOBAL_RATE_LIMIT", HIGH_GLOBAL_RATE_LIMIT), ("FRIENDLY_BOT", FRIENDLY_BOT), ("FRIENDLY_BOT_MANUAL_APPROVAL", FRIENDLY_BOT_MANUAL_APPROVAL), ("SPAMMER", SPAMMER), ("PROFILE_HIDDEN", PROFILE_HIDDEN), ("DELETED", DELETED), ("SELF_DELETED", SELF_DELETED), ("DISABLED", DISABLED), ("HAS_SESSION_STARTED", HAS_SESSION_STARTED), ("RATE_LIMIT_BYPASS", RATE_LIMIT_BYPASS), ("REPORT_BANNED", REPORT_BANNED), ("VERIFIED_NOT_UNDERAGE", VERIFIED_NOT_UNDERAGE), ("ACCOUNT_LIMITED", ACCOUNT_LIMITED), ("HAS_DISMISSED_PREMIUM_ONBOARDING", HAS_DISMISSED_PREMIUM_ONBOARDING), ("APP_STORE_REVIEWER", APP_STORE_REVIEWER), ("SUPPRESS_UNPRIVILEGED_MENTIONS", SUPPRESS_UNPRIVILEGED_MENTIONS), ("MATURE_CONTENT_UNLOCKED", MATURE_CONTENT_UNLOCKED), ("LEGAL_HOLD", LEGAL_HOLD), ("LIMIT_EXEMPT", LIMIT_EXEMPT)];
    }
    pub mod user_notification_settings {
        pub const ALL_MESSAGES: u32 = 0;
        pub const ONLY_MENTIONS: u32 = 1;
        pub const NO_MESSAGES: u32 = 2;
        pub const INHERIT: u32 = 3;
        pub const ENTRIES: &[(&str, u32)] = &[("ALL_MESSAGES", ALL_MESSAGES), ("ONLY_MENTIONS", ONLY_MENTIONS), ("NO_MESSAGES", NO_MESSAGES), ("INHERIT", INHERIT)];
    }
    pub mod user_notification_settings_descriptions {
        pub const ALL_MESSAGES: &str = "Receive notifications for all messages";
        pub const ONLY_MENTIONS: &str = "Only receive notifications for mentions";
        pub const NO_MESSAGES: &str = "Do not receive any notifications";
        pub const INHERIT: &str = "Inherit notification settings from parent";
        pub const ENTRIES: &[(&str, &str)] = &[("ALL_MESSAGES", ALL_MESSAGES), ("ONLY_MENTIONS", ONLY_MENTIONS), ("NO_MESSAGES", NO_MESSAGES), ("INHERIT", INHERIT)];
    }
    pub mod user_premium_types {
        pub const NONE: u32 = 0;
        pub const SUBSCRIPTION: u32 = 1;
        pub const LIFETIME: u32 = 2;
        pub const ENTRIES: &[(&str, u32)] = &[("NONE", NONE), ("SUBSCRIPTION", SUBSCRIPTION), ("LIFETIME", LIFETIME)];
    }
    pub mod user_premium_types_descriptions {
        pub const NONE: &str = "No premium subscription";
        pub const SUBSCRIPTION: &str = "Active premium subscription";
        pub const LIFETIME: &str = "Lifetime premium subscription";
        pub const ENTRIES: &[(&str, &str)] = &[("NONE", NONE), ("SUBSCRIPTION", SUBSCRIPTION), ("LIFETIME", LIFETIME)];
    }
    pub const VOICE_ACTIVITY_SHARING_COOLDOWN_MS: u32 = 86400000;
}

/// `packages/constants/src/UserTraitConstants.ts`
pub mod user_trait_constants {
    pub mod user_traits {
        pub const SSO: &str = "sso";
        pub const PASSKEY: &str = "passkey";
        pub const DOB_DEFERRED: &str = "dob_deferred";
        pub const DOB_SKIPPED: &str = "dob_skipped";
        pub const BELOW_MINIMUM_AGE: &str = "below_minimum_age";
        pub const ENTRIES: &[(&str, &str)] = &[("SSO", SSO), ("PASSKEY", PASSKEY), ("DOB_DEFERRED", DOB_DEFERRED), ("DOB_SKIPPED", DOB_SKIPPED), ("BELOW_MINIMUM_AGE", BELOW_MINIMUM_AGE)];
    }
}

/// `packages/constants/src/ValidationErrorCodes.ts`
pub mod validation_error_codes {
    pub mod validation_error_codes {
        pub const ACCENT_COLOR_CHANGED_TOO_MANY_TIMES: &str = "ACCENT_COLOR_CHANGED_TOO_MANY_TIMES";
        pub const AFK_CHANNEL_MUST_BE_IN_GUILD: &str = "AFK_CHANNEL_MUST_BE_IN_GUILD";
        pub const AFK_CHANNEL_MUST_BE_VOICE: &str = "AFK_CHANNEL_MUST_BE_VOICE";
        pub const STAGE_CHANNEL_CANNOT_BE_PEER_TO_PEER: &str = "STAGE_CHANNEL_CANNOT_BE_PEER_TO_PEER";
        pub const AGE_RESTRICTED: &str = "AGE_RESTRICTED";
        pub const ALL_CHANNELS_MUST_BELONG_TO_GUILD: &str = "ALL_CHANNELS_MUST_BELONG_TO_GUILD";
        pub const ANIMATED_AVATARS_REQUIRE_PREMIUM: &str = "ANIMATED_AVATARS_REQUIRE_PREMIUM";
        pub const ANIMATED_GUILD_BANNER_REQUIRES_FEATURE: &str = "ANIMATED_GUILD_BANNER_REQUIRES_FEATURE";
        pub const ATTACHMENT_ID_NOT_FOUND_IN_MESSAGE: &str = "ATTACHMENT_ID_NOT_FOUND_IN_MESSAGE";
        pub const ATTACHMENT_MUST_BE_IMAGE: &str = "ATTACHMENT_MUST_BE_IMAGE";
        pub const ATTACHMENTS_NOT_ALLOWED_FOR_MESSAGE: &str = "ATTACHMENTS_NOT_ALLOWED_FOR_MESSAGE";
        pub const AVATAR_CHANGED_TOO_MANY_TIMES: &str = "AVATAR_CHANGED_TOO_MANY_TIMES";
        pub const BANNER_CHANGED_TOO_MANY_TIMES: &str = "BANNER_CHANGED_TOO_MANY_TIMES";
        pub const BANNERS_REQUIRE_PREMIUM: &str = "BANNERS_REQUIRE_PREMIUM";
        pub const BASE64_LENGTH_INVALID: &str = "BASE64_LENGTH_INVALID";
        pub const BIO_CHANGED_TOO_MANY_TIMES: &str = "BIO_CHANGED_TOO_MANY_TIMES";
        pub const CANNOT_ADD_YOURSELF_TO_GROUP_DM: &str = "CANNOT_ADD_YOURSELF_TO_GROUP_DM";
        pub const CANNOT_DELETE_MORE_THAN_100_MESSAGES: &str = "CANNOT_DELETE_MORE_THAN_100_MESSAGES";
        pub const CANNOT_DM_YOURSELF: &str = "CANNOT_DM_YOURSELF";
        pub const CANNOT_EDIT_ATTACHMENT_METADATA: &str = "CANNOT_EDIT_ATTACHMENT_METADATA";
        pub const CANNOT_LEAVE_GUILD_AS_OWNER: &str = "CANNOT_LEAVE_GUILD_AS_OWNER";
        pub const CANNOT_POSITION_CHANNEL_RELATIVE_TO_ITSELF: &str = "CANNOT_POSITION_CHANNEL_RELATIVE_TO_ITSELF";
        pub const CANNOT_PRELOAD_MORE_THAN_100_CHANNELS: &str = "CANNOT_PRELOAD_MORE_THAN_100_CHANNELS";
        pub const CANNOT_REFERENCE_ATTACHMENTS_WITHOUT_ATTACHMENTS: &str = "CANNOT_REFERENCE_ATTACHMENTS_WITHOUT_ATTACHMENTS";
        pub const CANNOT_REORDER_EVERYONE_ROLE: &str = "CANNOT_REORDER_EVERYONE_ROLE";
        pub const CANNOT_REPLY_TO_SYSTEM_MESSAGE: &str = "CANNOT_REPLY_TO_SYSTEM_MESSAGE";
        pub const CANNOT_SET_HOIST_FOR_EVERYONE_ROLE: &str = "CANNOT_SET_HOIST_FOR_EVERYONE_ROLE";
        pub const CANNOT_SET_ICON_ON_EVERYONE_ROLE: &str = "CANNOT_SET_ICON_ON_EVERYONE_ROLE";
        pub const CANNOT_SPECIFY_BOTH_BEFORE_AND_AFTER: &str = "CANNOT_SPECIFY_BOTH_BEFORE_AND_AFTER";
        pub const CATEGORIES_CANNOT_HAVE_PARENT_CHANNEL: &str = "CATEGORIES_CANNOT_HAVE_PARENT_CHANNEL";
        pub const CATEGORIES_CANNOT_HAVE_PARENTS: &str = "CATEGORIES_CANNOT_HAVE_PARENTS";
        pub const CHANGING_DISCRIMINATOR_REQUIRES_PREMIUM: &str = "CHANGING_DISCRIMINATOR_REQUIRES_PREMIUM";
        pub const CHANNEL_DOES_NOT_EXIST: &str = "CHANNEL_DOES_NOT_EXIST";
        pub const CHANNEL_ID_IS_REQUIRED: &str = "CHANNEL_ID_IS_REQUIRED";
        pub const CHANNEL_MUST_BE_DM_OR_GROUP_DM: &str = "CHANNEL_MUST_BE_DM_OR_GROUP_DM";
        pub const CHANNEL_MUST_BE_VOICE: &str = "CHANNEL_MUST_BE_VOICE";
        pub const CHANNEL_NOT_FOUND: &str = "CHANNEL_NOT_FOUND";
        pub const COLOR_VALUE_TOO_HIGH: &str = "COLOR_VALUE_TOO_HIGH";
        pub const COLOR_VALUE_TOO_LOW: &str = "COLOR_VALUE_TOO_LOW";
        pub const CONTENT_EXCEEDS_MAX_LENGTH: &str = "CONTENT_EXCEEDS_MAX_LENGTH";
        pub const CONTEXT_CHANNEL_OR_GUILD_ID_REQUIRED: &str = "CONTEXT_CHANNEL_OR_GUILD_ID_REQUIRED";
        pub const CUSTOM_EMOJI_NOT_FOUND: &str = "CUSTOM_EMOJI_NOT_FOUND";
        pub const CUSTOM_EMOJIS_REQUIRE_PREMIUM_OUTSIDE_SOURCE: &str = "CUSTOM_EMOJIS_REQUIRE_PREMIUM_OUTSIDE_SOURCE";
        pub const CUSTOM_STICKER_NOT_FOUND: &str = "CUSTOM_STICKER_NOT_FOUND";
        pub const CUSTOM_STICKERS_IN_DMS_REQUIRE_PREMIUM: &str = "CUSTOM_STICKERS_IN_DMS_REQUIRE_PREMIUM";
        pub const CUSTOM_STICKERS_REQUIRE_PREMIUM_OUTSIDE_SOURCE: &str = "CUSTOM_STICKERS_REQUIRE_PREMIUM_OUTSIDE_SOURCE";
        pub const DISCRIMINATOR_INVALID_FORMAT: &str = "DISCRIMINATOR_INVALID_FORMAT";
        pub const DISCRIMINATOR_NOT_SUPPORTED_ON_INSTANCE: &str = "DISCRIMINATOR_NOT_SUPPORTED_ON_INSTANCE";
        pub const DISCRIMINATOR_OUT_OF_RANGE: &str = "DISCRIMINATOR_OUT_OF_RANGE";
        pub const DUPLICATE_ATTACHMENT_IDS_NOT_ALLOWED: &str = "DUPLICATE_ATTACHMENT_IDS_NOT_ALLOWED";
        pub const DUPLICATE_FILE_INDEX: &str = "DUPLICATE_FILE_INDEX";
        pub const DUPLICATE_RECIPIENTS_NOT_ALLOWED: &str = "DUPLICATE_RECIPIENTS_NOT_ALLOWED";
        pub const DUPLICATE_SELF_ASSIGNABLE_ROLE: &str = "DUPLICATE_SELF_ASSIGNABLE_ROLE";
        pub const SELF_ASSIGNABLE_ROLE_HAS_ELEVATED_PERMISSIONS: &str = "SELF_ASSIGNABLE_ROLE_HAS_ELEVATED_PERMISSIONS";
        pub const SELF_ASSIGNABLE_ROLE_ABOVE_MODERATOR_ROLES: &str = "SELF_ASSIGNABLE_ROLE_ABOVE_MODERATOR_ROLES";
        pub const VOICE_MESSAGES_ATTACHMENT_MUST_BE_AUDIO: &str = "VOICE_MESSAGES_ATTACHMENT_MUST_BE_AUDIO";
        pub const VOICE_MESSAGES_ATTACHMENT_WAVEFORM_REQUIRED: &str = "VOICE_MESSAGES_ATTACHMENT_WAVEFORM_REQUIRED";
        pub const VOICE_MESSAGES_ATTACHMENT_DURATION_REQUIRED: &str = "VOICE_MESSAGES_ATTACHMENT_DURATION_REQUIRED";
        pub const VOICE_MESSAGES_CANNOT_HAVE_CONTENT: &str = "VOICE_MESSAGES_CANNOT_HAVE_CONTENT";
        pub const VOICE_MESSAGES_CANNOT_HAVE_EMBEDS: &str = "VOICE_MESSAGES_CANNOT_HAVE_EMBEDS";
        pub const VOICE_MESSAGES_CANNOT_HAVE_A_POLL: &str = "VOICE_MESSAGES_CANNOT_HAVE_A_POLL";
        pub const VOICE_MESSAGES_CANNOT_HAVE_FAVORITE_MEMES: &str = "VOICE_MESSAGES_CANNOT_HAVE_FAVORITE_MEMES";
        pub const VOICE_MESSAGES_CANNOT_HAVE_STICKERS: &str = "VOICE_MESSAGES_CANNOT_HAVE_STICKERS";
        pub const VOICE_MESSAGES_DURATION_EXCEEDS_LIMIT: &str = "VOICE_MESSAGES_DURATION_EXCEEDS_LIMIT";
        pub const VOICE_MESSAGES_REQUIRE_SINGLE_ATTACHMENT: &str = "VOICE_MESSAGES_REQUIRE_SINGLE_ATTACHMENT";
        pub const EMAIL_ALREADY_IN_USE: &str = "EMAIL_ALREADY_IN_USE";
        pub const EMAIL_IS_REQUIRED: &str = "EMAIL_IS_REQUIRED";
        pub const EMAIL_LENGTH_INVALID: &str = "EMAIL_LENGTH_INVALID";
        pub const EMAIL_MUST_BE_CHANGED_VIA_TOKEN: &str = "EMAIL_MUST_BE_CHANGED_VIA_TOKEN";
        pub const TAG_STYLE_REQUIRES_EMAIL_SIGN_IN: &str = "TAG_STYLE_REQUIRES_EMAIL_SIGN_IN";
        pub const INSTANT_ACCOUNTS_REQUIRE_CAPTCHA: &str = "INSTANT_ACCOUNTS_REQUIRE_CAPTCHA";
        pub const CAPTCHA_REQUIRED_BY_INSTANT_ACCOUNTS: &str = "CAPTCHA_REQUIRED_BY_INSTANT_ACCOUNTS";
        pub const IDENTIFIER_FIRST_REQUIRES_EMAIL_IDENTITY: &str = "IDENTIFIER_FIRST_REQUIRES_EMAIL_IDENTITY";
        pub const EMAIL_DELIVERY_REQUIRES_EMAIL_IDENTITY: &str = "EMAIL_DELIVERY_REQUIRES_EMAIL_IDENTITY";
        pub const VERIFICATION_BASIS_REQUIRES_EMAIL_DELIVERY: &str = "VERIFICATION_BASIS_REQUIRES_EMAIL_DELIVERY";
        pub const EMAIL_TOKEN_EXPIRED: &str = "EMAIL_TOKEN_EXPIRED";
        pub const EMAIL_DOMAIN_CANNOT_RECEIVE_MAIL: &str = "EMAIL_DOMAIN_CANNOT_RECEIVE_MAIL";
        pub const EMAIL_DOMAIN_NOT_ALLOWED: &str = "EMAIL_DOMAIN_NOT_ALLOWED";
        pub const EMAIL_DOMAIN_NOT_ALLOWED_FOR_SSO: &str = "EMAIL_DOMAIN_NOT_ALLOWED_FOR_SSO";
        pub const ENFORCEMENT_AUTOMATION_NOT_ALLOWED: &str = "ENFORCEMENT_AUTOMATION_NOT_ALLOWED";
        pub const ENFORCEMENT_CONFIRMATIONS_REQUIRED: &str = "ENFORCEMENT_CONFIRMATIONS_REQUIRED";
        pub const ENFORCEMENT_EVIDENCE_DM_UNREPORTED: &str = "ENFORCEMENT_EVIDENCE_DM_UNREPORTED";
        pub const ENFORCEMENT_EVIDENCE_NOT_ALLOWED: &str = "ENFORCEMENT_EVIDENCE_NOT_ALLOWED";
        pub const ENFORCEMENT_EVIDENCE_NOT_FOUND: &str = "ENFORCEMENT_EVIDENCE_NOT_FOUND";
        pub const ENFORCEMENT_EVIDENCE_NOT_SUBJECT: &str = "ENFORCEMENT_EVIDENCE_NOT_SUBJECT";
        pub const ENFORCEMENT_EVIDENCE_REQUIRED: &str = "ENFORCEMENT_EVIDENCE_REQUIRED";
        pub const ENFORCEMENT_FACTS_REQUIRED: &str = "ENFORCEMENT_FACTS_REQUIRED";
        pub const ENFORCEMENT_INTERNAL_NOTE_REQUIRED: &str = "ENFORCEMENT_INTERNAL_NOTE_REQUIRED";
        pub const ENFORCEMENT_KIND_NOT_ALLOWED: &str = "ENFORCEMENT_KIND_NOT_ALLOWED";
        pub const ENFORCEMENT_LIMIT_END_INVALID: &str = "ENFORCEMENT_LIMIT_END_INVALID";
        pub const ENFORCEMENT_LIMIT_NOT_ALLOWED: &str = "ENFORCEMENT_LIMIT_NOT_ALLOWED";
        pub const ENFORCEMENT_NETWORK_BLOCK_NOT_ALLOWED: &str = "ENFORCEMENT_NETWORK_BLOCK_NOT_ALLOWED";
        pub const ENFORCEMENT_NETWORK_SHARED: &str = "ENFORCEMENT_NETWORK_SHARED";
        pub const ENFORCEMENT_NETWORK_UNKNOWN: &str = "ENFORCEMENT_NETWORK_UNKNOWN";
        pub const ENFORCEMENT_OUTCOME_NOT_ALLOWED: &str = "ENFORCEMENT_OUTCOME_NOT_ALLOWED";
        pub const ENFORCEMENT_PERMANENT_REQUIRED: &str = "ENFORCEMENT_PERMANENT_REQUIRED";
        pub const ENFORCEMENT_REPORT_MISMATCH: &str = "ENFORCEMENT_REPORT_MISMATCH";
        pub const ENFORCEMENT_REPORT_REQUIRED: &str = "ENFORCEMENT_REPORT_REQUIRED";
        pub const ENFORCEMENT_RIGHTS_HOLDER_NOT_ALLOWED: &str = "ENFORCEMENT_RIGHTS_HOLDER_NOT_ALLOWED";
        pub const ENFORCEMENT_RIGHTS_HOLDER_REQUIRED: &str = "ENFORCEMENT_RIGHTS_HOLDER_REQUIRED";
        pub const ENFORCEMENT_STATEMENT_NOT_ALLOWED: &str = "ENFORCEMENT_STATEMENT_NOT_ALLOWED";
        pub const EMBED_INDEX_OUT_OF_BOUNDS: &str = "EMBED_INDEX_OUT_OF_BOUNDS";
        pub const EMBED_SPLASH_REQUIRES_FEATURE: &str = "EMBED_SPLASH_REQUIRES_FEATURE";
        pub const EMBEDS_EXCEED_MAX_CHARACTERS: &str = "EMBEDS_EXCEED_MAX_CHARACTERS";
        pub const FAILED_TO_PARSE_MULTIPART_FORM_DATA: &str = "FAILED_TO_PARSE_MULTIPART_FORM_DATA";
        pub const FAILED_TO_FETCH_SSO_USER_INFO: &str = "FAILED_TO_FETCH_SSO_USER_INFO";
        pub const FAILED_TO_PARSE_SSO_USER_INFO: &str = "FAILED_TO_PARSE_SSO_USER_INFO";
        pub const FAILED_TO_UPLOAD_IMAGE: &str = "FAILED_TO_UPLOAD_IMAGE";
        pub const FAVORITE_MEME_NAME_REQUIRED: &str = "FAVORITE_MEME_NAME_REQUIRED";
        pub const FAVORITE_MEME_NOT_FOUND: &str = "FAVORITE_MEME_NOT_FOUND";
        pub const FILE_INDEX_EXCEEDS_MAXIMUM: &str = "FILE_INDEX_EXCEEDS_MAXIMUM";
        pub const FILE_NOT_FOUND: &str = "FILE_NOT_FOUND";
        pub const FLAG_REQUIRES_ENFORCEMENT_ROUTE: &str = "FLAG_REQUIRES_ENFORCEMENT_ROUTE";
        pub const FILENAME_LENGTH_INVALID: &str = "FILENAME_LENGTH_INVALID";
        pub const FORWARD_MESSAGES_CANNOT_CONTAIN_CONTENT: &str = "FORWARD_MESSAGES_CANNOT_CONTAIN_CONTENT";
        pub const FORWARD_REFERENCE_REQUIRES_CHANNEL_AND_MESSAGE: &str = "FORWARD_REFERENCE_REQUIRES_CHANNEL_AND_MESSAGE";
        pub const GIFT_QUANTITY_NOT_ALLOWED: &str = "GIFT_QUANTITY_NOT_ALLOWED";
        pub const GIFT_RECIPIENT_AND_COMMUNITY_EXCLUSIVE: &str = "GIFT_RECIPIENT_AND_COMMUNITY_EXCLUSIVE";
        pub const GIFT_RECIPIENT_IS_SELF: &str = "GIFT_RECIPIENT_IS_SELF";
        pub const GLOBAL_NAME_CANNOT_CONTAIN_RESERVED_TERMS: &str = "GLOBAL_NAME_CANNOT_CONTAIN_RESERVED_TERMS";
        pub const GLOBAL_NAME_LENGTH_INVALID: &str = "GLOBAL_NAME_LENGTH_INVALID";
        pub const GLOBAL_NAME_RESERVED_VALUE: &str = "GLOBAL_NAME_RESERVED_VALUE";
        pub const GUILD_BANNER_REQUIRES_FEATURE: &str = "GUILD_BANNER_REQUIRES_FEATURE";
        pub const GUILD_FEATURE_NOT_TOGGLEABLE: &str = "GUILD_FEATURE_NOT_TOGGLEABLE";
        pub const DISCOVERABLE_GUILD_VERIFICATION_LEVEL_TOO_LOW: &str = "DISCOVERABLE_GUILD_VERIFICATION_LEVEL_TOO_LOW";
        pub const GUILD_ID_REQUIRED_FOR_SEARCH_INDEX: &str = "GUILD_ID_REQUIRED_FOR_SEARCH_INDEX";
        pub const GUILD_ID_MUST_MATCH_REFERENCED_MESSAGE: &str = "GUILD_ID_MUST_MATCH_REFERENCED_MESSAGE";
        pub const IMAGE_DIMENSIONS_OUT_OF_RANGE: &str = "IMAGE_DIMENSIONS_OUT_OF_RANGE";
        pub const IMAGE_SIZE_EXCEEDS_LIMIT: &str = "IMAGE_SIZE_EXCEEDS_LIMIT";
        pub const INTEGER_OUT_OF_INT64_RANGE: &str = "INTEGER_OUT_OF_INT64_RANGE";
        pub const SNOWFLAKE_OUT_OF_RANGE: &str = "SNOWFLAKE_OUT_OF_RANGE";
        pub const IMPLAUSIBLE_DATE_OF_BIRTH: &str = "IMPLAUSIBLE_DATE_OF_BIRTH";
        pub const INVALID_ALLOWED_DOMAIN: &str = "INVALID_ALLOWED_DOMAIN";
        pub const INVALID_AUDIT_LOG_REASON: &str = "INVALID_AUDIT_LOG_REASON";
        pub const INVALID_BASE64_FORMAT: &str = "INVALID_BASE64_FORMAT";
        pub const INVALID_CHANNEL_ID: &str = "INVALID_CHANNEL_ID";
        pub const INVALID_CODE: &str = "INVALID_CODE";
        pub const INVALID_DATE_OF_BIRTH_FORMAT: &str = "INVALID_DATE_OF_BIRTH_FORMAT";
        pub const INVALID_EMAIL_ADDRESS: &str = "INVALID_EMAIL_ADDRESS";
        pub const INVALID_EMAIL_FORMAT: &str = "INVALID_EMAIL_FORMAT";
        pub const INVALID_EMAIL_LOCAL_PART: &str = "INVALID_EMAIL_LOCAL_PART";
        pub const INVALID_EMAIL_OR_PASSWORD: &str = "INVALID_EMAIL_OR_PASSWORD";
        pub const INVALID_EMAIL_TOKEN: &str = "INVALID_EMAIL_TOKEN";
        pub const INVALID_LOGIN_OR_PASSWORD: &str = "INVALID_LOGIN_OR_PASSWORD";
        pub const INSTANCE_ADDRESS_REQUIRED: &str = "INSTANCE_ADDRESS_REQUIRED";
        pub const INVALID_FILE_FIELD_NAME: &str = "INVALID_FILE_FIELD_NAME";
        pub const INVALID_FORMAT: &str = "INVALID_FORMAT";
        pub const INVALID_IMAGE_FORMAT: &str = "INVALID_IMAGE_FORMAT";
        pub const INVALID_INTEGER_FORMAT: &str = "INVALID_INTEGER_FORMAT";
        pub const INVALID_SNOWFLAKE_FORMAT: &str = "INVALID_SNOWFLAKE_FORMAT";
        pub const INVALID_ISO_TIMESTAMP: &str = "INVALID_ISO_TIMESTAMP";
        pub const INVALID_JSON_IN_PAYLOAD_JSON: &str = "INVALID_JSON_IN_PAYLOAD_JSON";
        pub const INVALID_MESSAGE_DATA: &str = "INVALID_MESSAGE_DATA";
        pub const INVALID_MFA_CODE: &str = "INVALID_MFA_CODE";
        pub const INVALID_OR_EXPIRED_AUTHORIZATION_TICKET: &str = "INVALID_OR_EXPIRED_AUTHORIZATION_TICKET";
        pub const INVALID_OR_EXPIRED_AUTHORIZATION_TOKEN: &str = "INVALID_OR_EXPIRED_AUTHORIZATION_TOKEN";
        pub const INVALID_OR_EXPIRED_RESET_TOKEN: &str = "INVALID_OR_EXPIRED_RESET_TOKEN";
        pub const INVALID_OR_EXPIRED_REVERT_TOKEN: &str = "INVALID_OR_EXPIRED_REVERT_TOKEN";
        pub const INVALID_OR_EXPIRED_SSO_STATE: &str = "INVALID_OR_EXPIRED_SSO_STATE";
        pub const INVALID_OR_EXPIRED_TICKET: &str = "INVALID_OR_EXPIRED_TICKET";
        pub const INVALID_OR_EXPIRED_VERIFICATION_TOKEN: &str = "INVALID_OR_EXPIRED_VERIFICATION_TOKEN";
        pub const INVALID_OR_RESTRICTED_RTC_REGION: &str = "INVALID_OR_RESTRICTED_RTC_REGION";
        pub const INVALID_PARENT_CHANNEL: &str = "INVALID_PARENT_CHANNEL";
        pub const INVALID_PASSWORD: &str = "INVALID_PASSWORD";
        pub const INVALID_PROOF_TOKEN: &str = "INVALID_PROOF_TOKEN";
        pub const INVALID_RECOVERY_KEY: &str = "INVALID_RECOVERY_KEY";
        pub const INVALID_ROLE_ID: &str = "INVALID_ROLE_ID";
        pub const INVALID_RTC_REGION: &str = "INVALID_RTC_REGION";
        pub const INVALID_SNOWFLAKE: &str = "INVALID_SNOWFLAKE";
        pub const INVALID_SSO_AUTHORIZATION_CODE: &str = "INVALID_SSO_AUTHORIZATION_CODE";
        pub const INVALID_SSO_TOKEN: &str = "INVALID_SSO_TOKEN";
        pub const INVALID_TIMEOUT_VALUE: &str = "INVALID_TIMEOUT_VALUE";
        pub const INVALID_TIMEZONE_IDENTIFIER: &str = "INVALID_TIMEZONE_IDENTIFIER";
        pub const INVALID_TRUSTED_DOMAINS: &str = "INVALID_TRUSTED_DOMAINS";
        pub const INVALID_URL_FORMAT: &str = "INVALID_URL_FORMAT";
        pub const INVALID_URL_OR_ATTACHMENT_FORMAT: &str = "INVALID_URL_OR_ATTACHMENT_FORMAT";
        pub const INVALID_VERIFICATION_CODE: &str = "INVALID_VERIFICATION_CODE";
        pub const INVITE_SPLASH_REQUIRES_FEATURE: &str = "INVITE_SPLASH_REQUIRES_FEATURE";
        pub const MEDIA_ALREADY_IN_FAVORITE_MEMES: &str = "MEDIA_ALREADY_IN_FAVORITE_MEMES";
        pub const MAX_FAVORITE_MEME_TAGS_EXCEEDED: &str = "MAX_FAVORITE_MEME_TAGS_EXCEEDED";
        pub const MESSAGE_HISTORY_CUTOFF_BEFORE_GUILD_CREATION: &str = "MESSAGE_HISTORY_CUTOFF_BEFORE_GUILD_CREATION";
        pub const MESSAGE_HISTORY_CUTOFF_IN_FUTURE: &str = "MESSAGE_HISTORY_CUTOFF_IN_FUTURE";
        pub const MESSAGE_IDS_CANNOT_BE_EMPTY: &str = "MESSAGE_IDS_CANNOT_BE_EMPTY";
        pub const MESSAGE_SHRED_PREVIEW_CHANGED: &str = "MESSAGE_SHRED_PREVIEW_CHANGED";
        pub const MESSAGES_ARRAY_REQUIRED_AND_NOT_EMPTY: &str = "MESSAGES_ARRAY_REQUIRED_AND_NOT_EMPTY";
        pub const MESSAGES_WITH_SNAPSHOTS_CANNOT_BE_EDITED: &str = "MESSAGES_WITH_SNAPSHOTS_CANNOT_BE_EDITED";
        pub const MODERATION_BASIS_REQUIRED: &str = "MODERATION_BASIS_REQUIRED";
        pub const MULTIPLE_FILES_FOR_INDEX_NOT_ALLOWED: &str = "MULTIPLE_FILES_FOR_INDEX_NOT_ALLOWED";
        pub const SEARCH_FILTER_NEEDS_MEMBERSHIP: &str = "SEARCH_FILTER_NEEDS_MEMBERSHIP";
        pub const MUST_AGREE_TO_TOS_AND_PRIVACY_POLICY: &str = "MUST_AGREE_TO_TOS_AND_PRIVACY_POLICY";
        pub const MUST_BE_MINIMUM_AGE: &str = "MUST_BE_MINIMUM_AGE";
        pub const MUST_ENABLE_2_FA_BEFORE_REQUIRING_FOR_MODS: &str = "MUST_ENABLE_2FA_BEFORE_REQUIRING_FOR_MODS";
        pub const MUST_HAVE_EMAIL_TO_CHANGE_IT: &str = "MUST_HAVE_EMAIL_TO_CHANGE_IT";
        pub const MUST_START_SESSION_BEFORE_SENDING: &str = "MUST_START_SESSION_BEFORE_SENDING";
        pub const NAME_EMPTY_AFTER_NORMALIZATION: &str = "NAME_EMPTY_AFTER_NORMALIZATION";
        pub const NEW_EMAIL_MUST_BE_DIFFERENT: &str = "NEW_EMAIL_MUST_BE_DIFFERENT";
        pub const NO_FILE_FOR_ATTACHMENT_METADATA: &str = "NO_FILE_FOR_ATTACHMENT_METADATA";
        pub const NO_FILE_FOR_ATTACHMENT: &str = "NO_FILE_FOR_ATTACHMENT";
        pub const NO_NEW_EMAIL_REQUESTED: &str = "NO_NEW_EMAIL_REQUESTED";
        pub const NO_ORIGINAL_EMAIL_ON_RECORD: &str = "NO_ORIGINAL_EMAIL_ON_RECORD";
        pub const NO_UPLOADED_PARTS_TO_FINALIZE: &str = "NO_UPLOADED_PARTS_TO_FINALIZE";
        pub const NO_VALID_MEDIA_IN_MESSAGE: &str = "NO_VALID_MEDIA_IN_MESSAGE";
        pub const NOT_A_VALID_UNICODE_EMOJI: &str = "NOT_A_VALID_UNICODE_EMOJI";
        pub const ORIGINAL_EMAIL_ALREADY_VERIFIED: &str = "ORIGINAL_EMAIL_ALREADY_VERIFIED";
        pub const ORIGINAL_EMAIL_MUST_BE_VERIFIED_FIRST: &str = "ORIGINAL_EMAIL_MUST_BE_VERIFIED_FIRST";
        pub const ORIGINAL_VERIFICATION_NOT_REQUIRED: &str = "ORIGINAL_VERIFICATION_NOT_REQUIRED";
        pub const PARENT_CHANNEL_NOT_IN_GUILD: &str = "PARENT_CHANNEL_NOT_IN_GUILD";
        pub const PARENT_MUST_BE_CATEGORY: &str = "PARENT_MUST_BE_CATEGORY";
        pub const PARSE_AND_USERS_OR_ROLES_CANNOT_BE_USED_TOGETHER: &str = "PARSE_AND_USERS_OR_ROLES_CANNOT_BE_USED_TOGETHER";
        pub const PASSWORD_IS_TOO_COMMON: &str = "PASSWORD_IS_TOO_COMMON";
        pub const PASSWORD_LENGTH_INVALID: &str = "PASSWORD_LENGTH_INVALID";
        pub const PASSWORD_NOT_SET: &str = "PASSWORD_NOT_SET";
        pub const PRECEDING_CHANNEL_MUST_SHARE_PARENT: &str = "PRECEDING_CHANNEL_MUST_SHARE_PARENT";
        pub const PRECEDING_CHANNEL_NOT_IN_GUILD: &str = "PRECEDING_CHANNEL_NOT_IN_GUILD";
        pub const PRONOUNS_CHANGED_TOO_MANY_TIMES: &str = "PRONOUNS_CHANGED_TOO_MANY_TIMES";
        pub const RECIPIENT_IDS_CANNOT_BE_EMPTY: &str = "RECIPIENT_IDS_CANNOT_BE_EMPTY";
        pub const REFERENCED_ATTACHMENT_NOT_FOUND: &str = "REFERENCED_ATTACHMENT_NOT_FOUND";
        pub const REPORT_OUTCOME_INVALID: &str = "REPORT_OUTCOME_INVALID";
        pub const ROLE_ICON_AND_EMOJI_EXCLUSIVE: &str = "ROLE_ICON_AND_EMOJI_EXCLUSIVE";
        pub const ROLE_ICON_SOURCE_AND_ICON_EXCLUSIVE: &str = "ROLE_ICON_SOURCE_AND_ICON_EXCLUSIVE";
        pub const SESSION_TIMEOUT: &str = "SESSION_TIMEOUT";
        pub const SETUP_TOKEN_INVALID: &str = "SETUP_TOKEN_INVALID";
        pub const SETUP_TOKEN_REQUIRED: &str = "SETUP_TOKEN_REQUIRED";
        pub const SMTP_HOST_REQUIRED: &str = "SMTP_HOST_REQUIRED";
        pub const SSO_ACCOUNT_LINKED_TO_ANOTHER_IDENTITY: &str = "SSO_ACCOUNT_LINKED_TO_ANOTHER_IDENTITY";
        pub const SSO_ACCOUNT_LINK_REQUIRES_SIGN_IN: &str = "SSO_ACCOUNT_LINK_REQUIRES_SIGN_IN";
        pub const SSO_DISCOVERY_FAILED: &str = "SSO_DISCOVERY_FAILED";
        pub const SSO_EMAIL_NOT_VERIFIED: &str = "SSO_EMAIL_NOT_VERIFIED";
        pub const SSO_IDENTITY_LINKED_TO_ANOTHER_ACCOUNT: &str = "SSO_IDENTITY_LINKED_TO_ANOTHER_ACCOUNT";
        pub const SSO_IDENTITY_MISMATCH: &str = "SSO_IDENTITY_MISMATCH";
        pub const SSO_ISSUER_CHANGE_HAS_IDENTITIES: &str = "SSO_ISSUER_CHANGE_HAS_IDENTITIES";
        pub const SSO_ISSUER_REQUIRED: &str = "SSO_ISSUER_REQUIRED";
        pub const SSO_MISCONFIGURED: &str = "SSO_MISCONFIGURED";
        pub const SSO_PROVIDER_DID_NOT_RETURN_EMAIL: &str = "SSO_PROVIDER_DID_NOT_RETURN_EMAIL";
        pub const SSO_TEST_CODE_MISSING_EMAIL: &str = "SSO_TEST_CODE_MISSING_EMAIL";
        pub const SSO_UNABLE_TO_ALLOCATE_DISCRIMINATOR: &str = "SSO_UNABLE_TO_ALLOCATE_DISCRIMINATOR";
        pub const SSO_USER_INFO_SIGNED_RESPONSE_UNSUPPORTED: &str = "SSO_USER_INFO_SIGNED_RESPONSE_UNSUPPORTED";
        pub const STRING_LENGTH_EXACT: &str = "STRING_LENGTH_EXACT";
        pub const STRING_LENGTH_INVALID: &str = "STRING_LENGTH_INVALID";
        pub const SYSTEM_CHANNEL_MUST_BE_IN_GUILD: &str = "SYSTEM_CHANNEL_MUST_BE_IN_GUILD";
        pub const SYSTEM_CHANNEL_MUST_BE_TEXT: &str = "SYSTEM_CHANNEL_MUST_BE_TEXT";
        pub const TAG_ALREADY_TAKEN: &str = "TAG_ALREADY_TAKEN";
        pub const THIS_VANITY_URL_IS_ALREADY_TAKEN: &str = "THIS_VANITY_URL_IS_ALREADY_TAKEN";
        pub const TICKET_ALREADY_COMPLETED: &str = "TICKET_ALREADY_COMPLETED";
        pub const TIMEOUT_CANNOT_EXCEED_365_DAYS: &str = "TIMEOUT_CANNOT_EXCEED_365_DAYS";
        pub const TOTP_NOT_ENABLED: &str = "TOTP_NOT_ENABLED";
        pub const TOO_LARGE: &str = "TOO_LARGE";
        pub const TOO_MANY_EMBEDS: &str = "TOO_MANY_EMBEDS";
        pub const POLL_ANSWERS_REQUIRED: &str = "POLL_ANSWERS_REQUIRED";
        pub const DUPLICATE_POLL_ANSWER_IDS_NOT_ALLOWED: &str = "DUPLICATE_POLL_ANSWER_IDS_NOT_ALLOWED";
        pub const TOO_MANY_POLL_ANSWERS: &str = "TOO_MANY_POLL_ANSWERS";
        pub const POLL_DURATION_OUT_OF_RANGE: &str = "POLL_DURATION_OUT_OF_RANGE";
        pub const POLL_LAYOUT_TYPE_INVALID: &str = "POLL_LAYOUT_TYPE_INVALID";
        pub const POLL_QUESTION_TOO_LONG: &str = "POLL_QUESTION_TOO_LONG";
        pub const POLL_ANSWER_TOO_LONG: &str = "POLL_ANSWER_TOO_LONG";
        pub const TOO_MANY_FILES: &str = "TOO_MANY_FILES";
        pub const TOO_MANY_USERS_WITH_THIS_USERNAME: &str = "TOO_MANY_USERS_WITH_THIS_USERNAME";
        pub const TOO_MANY_USERS_WITH_USERNAME_TRY_DIFFERENT: &str = "TOO_MANY_USERS_WITH_USERNAME_TRY_DIFFERENT";
        pub const UNCLAIMED_ACCOUNTS_CAN_ONLY_SET_EMAIL_VIA_TOKEN: &str = "UNCLAIMED_ACCOUNTS_CAN_ONLY_SET_EMAIL_VIA_TOKEN";
        pub const UNRESOLVED_ATTACHMENT_URL: &str = "UNRESOLVED_ATTACHMENT_URL";
        pub const UPLOADED_ATTACHMENT_NOT_FOUND: &str = "UPLOADED_ATTACHMENT_NOT_FOUND";
        pub const UPLOADED_PARTS_MISSING: &str = "UPLOADED_PARTS_MISSING";
        pub const URL_HOSTNAME_NOT_RESOLVABLE: &str = "URL_HOSTNAME_NOT_RESOLVABLE";
        pub const URL_LENGTH_INVALID: &str = "URL_LENGTH_INVALID";
        pub const URL_MUST_USE_HTTPS: &str = "URL_MUST_USE_HTTPS";
        pub const URL_NOT_PUBLICLY_ROUTABLE: &str = "URL_NOT_PUBLICLY_ROUTABLE";
        pub const USER_DOES_NOT_HAVE_AN_EMAIL_ADDRESS: &str = "USER_DOES_NOT_HAVE_AN_EMAIL_ADDRESS";
        pub const USER_IS_NOT_BANNED: &str = "USER_IS_NOT_BANNED";
        pub const USER_MUST_BE_A_BOT_TO_BE_MARKED_AS_A_SYSTEM_USER: &str = "USER_MUST_BE_A_BOT_TO_BE_MARKED_AS_A_SYSTEM_USER";
        pub const USER_NOT_IN_CHANNEL: &str = "USER_NOT_IN_CHANNEL";
        pub const USERNAME_ALREADY_TAKEN: &str = "USERNAME_ALREADY_TAKEN";
        pub const USERNAME_CANNOT_CONTAIN_RESERVED_TERMS: &str = "USERNAME_CANNOT_CONTAIN_RESERVED_TERMS";
        pub const USERNAME_CHANGED_TOO_MANY_TIMES: &str = "USERNAME_CHANGED_TOO_MANY_TIMES";
        pub const USERNAME_INVALID_CHARACTERS: &str = "USERNAME_INVALID_CHARACTERS";
        pub const USERNAME_LENGTH_INVALID: &str = "USERNAME_LENGTH_INVALID";
        pub const USERNAME_RESERVED_VALUE: &str = "USERNAME_RESERVED_VALUE";
        pub const VALUE_MUST_BE_INTEGER_IN_RANGE: &str = "VALUE_MUST_BE_INTEGER_IN_RANGE";
        pub const VOICE_ACTIVITY_SHARING_ON_COOLDOWN: &str = "VOICE_ACTIVITY_SHARING_ON_COOLDOWN";
        pub const VANITY_URL_CODE_ALREADY_TAKEN: &str = "VANITY_URL_CODE_ALREADY_TAKEN";
        pub const VANITY_URL_CODE_CANNOT_CONTAIN_FLUXER: &str = "VANITY_URL_CODE_CANNOT_CONTAIN_FLUXER";
        pub const VANITY_URL_CODE_LENGTH_INVALID: &str = "VANITY_URL_CODE_LENGTH_INVALID";
        pub const VANITY_URL_INVALID_CHARACTERS: &str = "VANITY_URL_INVALID_CHARACTERS";
        pub const VANITY_URL_REQUIRES_FEATURE: &str = "VANITY_URL_REQUIRES_FEATURE";
        pub const VERIFICATION_CODE_EXPIRED: &str = "VERIFICATION_CODE_EXPIRED";
        pub const VERIFICATION_CODE_NOT_ISSUED: &str = "VERIFICATION_CODE_NOT_ISSUED";
        pub const VISIONARY_REQUIRED_FOR_DISCRIMINATOR: &str = "VISIONARY_REQUIRED_FOR_DISCRIMINATOR";
        pub const BOT_DISCRIMINATOR_CANNOT_BE_CHANGED: &str = "BOT_DISCRIMINATOR_CANNOT_BE_CHANGED";
        pub const BOT_SEARCH_SCOPE_UNAVAILABLE: &str = "BOT_SEARCH_SCOPE_UNAVAILABLE";
        pub const VOICE_CHANNELS_CANNOT_BE_ABOVE_TEXT_CHANNELS: &str = "VOICE_CHANNELS_CANNOT_BE_ABOVE_TEXT_CHANNELS";
        pub const WEBHOOK_NAME_LENGTH_INVALID: &str = "WEBHOOK_NAME_LENGTH_INVALID";
        pub const ENTRANCE_SOUND_INVALID_FORMAT: &str = "ENTRANCE_SOUND_INVALID_FORMAT";
        pub const ENTRANCE_SOUND_DURATION_EXCEEDS_LIMIT: &str = "ENTRANCE_SOUND_DURATION_EXCEEDS_LIMIT";
        pub const ENTRANCE_SOUND_SIZE_EXCEEDS_LIMIT: &str = "ENTRANCE_SOUND_SIZE_EXCEEDS_LIMIT";
        pub const ENTRANCE_SOUND_QUOTA_REACHED: &str = "ENTRANCE_SOUND_QUOTA_REACHED";
        pub const ENTRANCE_SOUND_NAME_LENGTH_INVALID: &str = "ENTRANCE_SOUND_NAME_LENGTH_INVALID";
        pub const ENTRANCE_SOUND_NOT_FOUND: &str = "ENTRANCE_SOUND_NOT_FOUND";
        pub const ENTRANCE_SOUND_INVALID_SCOPE: &str = "ENTRANCE_SOUND_INVALID_SCOPE";
        pub const ENTRIES: &[(&str, &str)] = &[("ACCENT_COLOR_CHANGED_TOO_MANY_TIMES", ACCENT_COLOR_CHANGED_TOO_MANY_TIMES), ("AFK_CHANNEL_MUST_BE_IN_GUILD", AFK_CHANNEL_MUST_BE_IN_GUILD), ("AFK_CHANNEL_MUST_BE_VOICE", AFK_CHANNEL_MUST_BE_VOICE), ("STAGE_CHANNEL_CANNOT_BE_PEER_TO_PEER", STAGE_CHANNEL_CANNOT_BE_PEER_TO_PEER), ("AGE_RESTRICTED", AGE_RESTRICTED), ("ALL_CHANNELS_MUST_BELONG_TO_GUILD", ALL_CHANNELS_MUST_BELONG_TO_GUILD), ("ANIMATED_AVATARS_REQUIRE_PREMIUM", ANIMATED_AVATARS_REQUIRE_PREMIUM), ("ANIMATED_GUILD_BANNER_REQUIRES_FEATURE", ANIMATED_GUILD_BANNER_REQUIRES_FEATURE), ("ATTACHMENT_ID_NOT_FOUND_IN_MESSAGE", ATTACHMENT_ID_NOT_FOUND_IN_MESSAGE), ("ATTACHMENT_MUST_BE_IMAGE", ATTACHMENT_MUST_BE_IMAGE), ("ATTACHMENTS_NOT_ALLOWED_FOR_MESSAGE", ATTACHMENTS_NOT_ALLOWED_FOR_MESSAGE), ("AVATAR_CHANGED_TOO_MANY_TIMES", AVATAR_CHANGED_TOO_MANY_TIMES), ("BANNER_CHANGED_TOO_MANY_TIMES", BANNER_CHANGED_TOO_MANY_TIMES), ("BANNERS_REQUIRE_PREMIUM", BANNERS_REQUIRE_PREMIUM), ("BASE64_LENGTH_INVALID", BASE64_LENGTH_INVALID), ("BIO_CHANGED_TOO_MANY_TIMES", BIO_CHANGED_TOO_MANY_TIMES), ("CANNOT_ADD_YOURSELF_TO_GROUP_DM", CANNOT_ADD_YOURSELF_TO_GROUP_DM), ("CANNOT_DELETE_MORE_THAN_100_MESSAGES", CANNOT_DELETE_MORE_THAN_100_MESSAGES), ("CANNOT_DM_YOURSELF", CANNOT_DM_YOURSELF), ("CANNOT_EDIT_ATTACHMENT_METADATA", CANNOT_EDIT_ATTACHMENT_METADATA), ("CANNOT_LEAVE_GUILD_AS_OWNER", CANNOT_LEAVE_GUILD_AS_OWNER), ("CANNOT_POSITION_CHANNEL_RELATIVE_TO_ITSELF", CANNOT_POSITION_CHANNEL_RELATIVE_TO_ITSELF), ("CANNOT_PRELOAD_MORE_THAN_100_CHANNELS", CANNOT_PRELOAD_MORE_THAN_100_CHANNELS), ("CANNOT_REFERENCE_ATTACHMENTS_WITHOUT_ATTACHMENTS", CANNOT_REFERENCE_ATTACHMENTS_WITHOUT_ATTACHMENTS), ("CANNOT_REORDER_EVERYONE_ROLE", CANNOT_REORDER_EVERYONE_ROLE), ("CANNOT_REPLY_TO_SYSTEM_MESSAGE", CANNOT_REPLY_TO_SYSTEM_MESSAGE), ("CANNOT_SET_HOIST_FOR_EVERYONE_ROLE", CANNOT_SET_HOIST_FOR_EVERYONE_ROLE), ("CANNOT_SET_ICON_ON_EVERYONE_ROLE", CANNOT_SET_ICON_ON_EVERYONE_ROLE), ("CANNOT_SPECIFY_BOTH_BEFORE_AND_AFTER", CANNOT_SPECIFY_BOTH_BEFORE_AND_AFTER), ("CATEGORIES_CANNOT_HAVE_PARENT_CHANNEL", CATEGORIES_CANNOT_HAVE_PARENT_CHANNEL), ("CATEGORIES_CANNOT_HAVE_PARENTS", CATEGORIES_CANNOT_HAVE_PARENTS), ("CHANGING_DISCRIMINATOR_REQUIRES_PREMIUM", CHANGING_DISCRIMINATOR_REQUIRES_PREMIUM), ("CHANNEL_DOES_NOT_EXIST", CHANNEL_DOES_NOT_EXIST), ("CHANNEL_ID_IS_REQUIRED", CHANNEL_ID_IS_REQUIRED), ("CHANNEL_MUST_BE_DM_OR_GROUP_DM", CHANNEL_MUST_BE_DM_OR_GROUP_DM), ("CHANNEL_MUST_BE_VOICE", CHANNEL_MUST_BE_VOICE), ("CHANNEL_NOT_FOUND", CHANNEL_NOT_FOUND), ("COLOR_VALUE_TOO_HIGH", COLOR_VALUE_TOO_HIGH), ("COLOR_VALUE_TOO_LOW", COLOR_VALUE_TOO_LOW), ("CONTENT_EXCEEDS_MAX_LENGTH", CONTENT_EXCEEDS_MAX_LENGTH), ("CONTEXT_CHANNEL_OR_GUILD_ID_REQUIRED", CONTEXT_CHANNEL_OR_GUILD_ID_REQUIRED), ("CUSTOM_EMOJI_NOT_FOUND", CUSTOM_EMOJI_NOT_FOUND), ("CUSTOM_EMOJIS_REQUIRE_PREMIUM_OUTSIDE_SOURCE", CUSTOM_EMOJIS_REQUIRE_PREMIUM_OUTSIDE_SOURCE), ("CUSTOM_STICKER_NOT_FOUND", CUSTOM_STICKER_NOT_FOUND), ("CUSTOM_STICKERS_IN_DMS_REQUIRE_PREMIUM", CUSTOM_STICKERS_IN_DMS_REQUIRE_PREMIUM), ("CUSTOM_STICKERS_REQUIRE_PREMIUM_OUTSIDE_SOURCE", CUSTOM_STICKERS_REQUIRE_PREMIUM_OUTSIDE_SOURCE), ("DISCRIMINATOR_INVALID_FORMAT", DISCRIMINATOR_INVALID_FORMAT), ("DISCRIMINATOR_NOT_SUPPORTED_ON_INSTANCE", DISCRIMINATOR_NOT_SUPPORTED_ON_INSTANCE), ("DISCRIMINATOR_OUT_OF_RANGE", DISCRIMINATOR_OUT_OF_RANGE), ("DUPLICATE_ATTACHMENT_IDS_NOT_ALLOWED", DUPLICATE_ATTACHMENT_IDS_NOT_ALLOWED), ("DUPLICATE_FILE_INDEX", DUPLICATE_FILE_INDEX), ("DUPLICATE_RECIPIENTS_NOT_ALLOWED", DUPLICATE_RECIPIENTS_NOT_ALLOWED), ("DUPLICATE_SELF_ASSIGNABLE_ROLE", DUPLICATE_SELF_ASSIGNABLE_ROLE), ("SELF_ASSIGNABLE_ROLE_HAS_ELEVATED_PERMISSIONS", SELF_ASSIGNABLE_ROLE_HAS_ELEVATED_PERMISSIONS), ("SELF_ASSIGNABLE_ROLE_ABOVE_MODERATOR_ROLES", SELF_ASSIGNABLE_ROLE_ABOVE_MODERATOR_ROLES), ("VOICE_MESSAGES_ATTACHMENT_MUST_BE_AUDIO", VOICE_MESSAGES_ATTACHMENT_MUST_BE_AUDIO), ("VOICE_MESSAGES_ATTACHMENT_WAVEFORM_REQUIRED", VOICE_MESSAGES_ATTACHMENT_WAVEFORM_REQUIRED), ("VOICE_MESSAGES_ATTACHMENT_DURATION_REQUIRED", VOICE_MESSAGES_ATTACHMENT_DURATION_REQUIRED), ("VOICE_MESSAGES_CANNOT_HAVE_CONTENT", VOICE_MESSAGES_CANNOT_HAVE_CONTENT), ("VOICE_MESSAGES_CANNOT_HAVE_EMBEDS", VOICE_MESSAGES_CANNOT_HAVE_EMBEDS), ("VOICE_MESSAGES_CANNOT_HAVE_A_POLL", VOICE_MESSAGES_CANNOT_HAVE_A_POLL), ("VOICE_MESSAGES_CANNOT_HAVE_FAVORITE_MEMES", VOICE_MESSAGES_CANNOT_HAVE_FAVORITE_MEMES), ("VOICE_MESSAGES_CANNOT_HAVE_STICKERS", VOICE_MESSAGES_CANNOT_HAVE_STICKERS), ("VOICE_MESSAGES_DURATION_EXCEEDS_LIMIT", VOICE_MESSAGES_DURATION_EXCEEDS_LIMIT), ("VOICE_MESSAGES_REQUIRE_SINGLE_ATTACHMENT", VOICE_MESSAGES_REQUIRE_SINGLE_ATTACHMENT), ("EMAIL_ALREADY_IN_USE", EMAIL_ALREADY_IN_USE), ("EMAIL_IS_REQUIRED", EMAIL_IS_REQUIRED), ("EMAIL_LENGTH_INVALID", EMAIL_LENGTH_INVALID), ("EMAIL_MUST_BE_CHANGED_VIA_TOKEN", EMAIL_MUST_BE_CHANGED_VIA_TOKEN), ("TAG_STYLE_REQUIRES_EMAIL_SIGN_IN", TAG_STYLE_REQUIRES_EMAIL_SIGN_IN), ("INSTANT_ACCOUNTS_REQUIRE_CAPTCHA", INSTANT_ACCOUNTS_REQUIRE_CAPTCHA), ("CAPTCHA_REQUIRED_BY_INSTANT_ACCOUNTS", CAPTCHA_REQUIRED_BY_INSTANT_ACCOUNTS), ("IDENTIFIER_FIRST_REQUIRES_EMAIL_IDENTITY", IDENTIFIER_FIRST_REQUIRES_EMAIL_IDENTITY), ("EMAIL_DELIVERY_REQUIRES_EMAIL_IDENTITY", EMAIL_DELIVERY_REQUIRES_EMAIL_IDENTITY), ("VERIFICATION_BASIS_REQUIRES_EMAIL_DELIVERY", VERIFICATION_BASIS_REQUIRES_EMAIL_DELIVERY), ("EMAIL_TOKEN_EXPIRED", EMAIL_TOKEN_EXPIRED), ("EMAIL_DOMAIN_CANNOT_RECEIVE_MAIL", EMAIL_DOMAIN_CANNOT_RECEIVE_MAIL), ("EMAIL_DOMAIN_NOT_ALLOWED", EMAIL_DOMAIN_NOT_ALLOWED), ("EMAIL_DOMAIN_NOT_ALLOWED_FOR_SSO", EMAIL_DOMAIN_NOT_ALLOWED_FOR_SSO), ("ENFORCEMENT_AUTOMATION_NOT_ALLOWED", ENFORCEMENT_AUTOMATION_NOT_ALLOWED), ("ENFORCEMENT_CONFIRMATIONS_REQUIRED", ENFORCEMENT_CONFIRMATIONS_REQUIRED), ("ENFORCEMENT_EVIDENCE_DM_UNREPORTED", ENFORCEMENT_EVIDENCE_DM_UNREPORTED), ("ENFORCEMENT_EVIDENCE_NOT_ALLOWED", ENFORCEMENT_EVIDENCE_NOT_ALLOWED), ("ENFORCEMENT_EVIDENCE_NOT_FOUND", ENFORCEMENT_EVIDENCE_NOT_FOUND), ("ENFORCEMENT_EVIDENCE_NOT_SUBJECT", ENFORCEMENT_EVIDENCE_NOT_SUBJECT), ("ENFORCEMENT_EVIDENCE_REQUIRED", ENFORCEMENT_EVIDENCE_REQUIRED), ("ENFORCEMENT_FACTS_REQUIRED", ENFORCEMENT_FACTS_REQUIRED), ("ENFORCEMENT_INTERNAL_NOTE_REQUIRED", ENFORCEMENT_INTERNAL_NOTE_REQUIRED), ("ENFORCEMENT_KIND_NOT_ALLOWED", ENFORCEMENT_KIND_NOT_ALLOWED), ("ENFORCEMENT_LIMIT_END_INVALID", ENFORCEMENT_LIMIT_END_INVALID), ("ENFORCEMENT_LIMIT_NOT_ALLOWED", ENFORCEMENT_LIMIT_NOT_ALLOWED), ("ENFORCEMENT_NETWORK_BLOCK_NOT_ALLOWED", ENFORCEMENT_NETWORK_BLOCK_NOT_ALLOWED), ("ENFORCEMENT_NETWORK_SHARED", ENFORCEMENT_NETWORK_SHARED), ("ENFORCEMENT_NETWORK_UNKNOWN", ENFORCEMENT_NETWORK_UNKNOWN), ("ENFORCEMENT_OUTCOME_NOT_ALLOWED", ENFORCEMENT_OUTCOME_NOT_ALLOWED), ("ENFORCEMENT_PERMANENT_REQUIRED", ENFORCEMENT_PERMANENT_REQUIRED), ("ENFORCEMENT_REPORT_MISMATCH", ENFORCEMENT_REPORT_MISMATCH), ("ENFORCEMENT_REPORT_REQUIRED", ENFORCEMENT_REPORT_REQUIRED), ("ENFORCEMENT_RIGHTS_HOLDER_NOT_ALLOWED", ENFORCEMENT_RIGHTS_HOLDER_NOT_ALLOWED), ("ENFORCEMENT_RIGHTS_HOLDER_REQUIRED", ENFORCEMENT_RIGHTS_HOLDER_REQUIRED), ("ENFORCEMENT_STATEMENT_NOT_ALLOWED", ENFORCEMENT_STATEMENT_NOT_ALLOWED), ("EMBED_INDEX_OUT_OF_BOUNDS", EMBED_INDEX_OUT_OF_BOUNDS), ("EMBED_SPLASH_REQUIRES_FEATURE", EMBED_SPLASH_REQUIRES_FEATURE), ("EMBEDS_EXCEED_MAX_CHARACTERS", EMBEDS_EXCEED_MAX_CHARACTERS), ("FAILED_TO_PARSE_MULTIPART_FORM_DATA", FAILED_TO_PARSE_MULTIPART_FORM_DATA), ("FAILED_TO_FETCH_SSO_USER_INFO", FAILED_TO_FETCH_SSO_USER_INFO), ("FAILED_TO_PARSE_SSO_USER_INFO", FAILED_TO_PARSE_SSO_USER_INFO), ("FAILED_TO_UPLOAD_IMAGE", FAILED_TO_UPLOAD_IMAGE), ("FAVORITE_MEME_NAME_REQUIRED", FAVORITE_MEME_NAME_REQUIRED), ("FAVORITE_MEME_NOT_FOUND", FAVORITE_MEME_NOT_FOUND), ("FILE_INDEX_EXCEEDS_MAXIMUM", FILE_INDEX_EXCEEDS_MAXIMUM), ("FILE_NOT_FOUND", FILE_NOT_FOUND), ("FLAG_REQUIRES_ENFORCEMENT_ROUTE", FLAG_REQUIRES_ENFORCEMENT_ROUTE), ("FILENAME_LENGTH_INVALID", FILENAME_LENGTH_INVALID), ("FORWARD_MESSAGES_CANNOT_CONTAIN_CONTENT", FORWARD_MESSAGES_CANNOT_CONTAIN_CONTENT), ("FORWARD_REFERENCE_REQUIRES_CHANNEL_AND_MESSAGE", FORWARD_REFERENCE_REQUIRES_CHANNEL_AND_MESSAGE), ("GIFT_QUANTITY_NOT_ALLOWED", GIFT_QUANTITY_NOT_ALLOWED), ("GIFT_RECIPIENT_AND_COMMUNITY_EXCLUSIVE", GIFT_RECIPIENT_AND_COMMUNITY_EXCLUSIVE), ("GIFT_RECIPIENT_IS_SELF", GIFT_RECIPIENT_IS_SELF), ("GLOBAL_NAME_CANNOT_CONTAIN_RESERVED_TERMS", GLOBAL_NAME_CANNOT_CONTAIN_RESERVED_TERMS), ("GLOBAL_NAME_LENGTH_INVALID", GLOBAL_NAME_LENGTH_INVALID), ("GLOBAL_NAME_RESERVED_VALUE", GLOBAL_NAME_RESERVED_VALUE), ("GUILD_BANNER_REQUIRES_FEATURE", GUILD_BANNER_REQUIRES_FEATURE), ("GUILD_FEATURE_NOT_TOGGLEABLE", GUILD_FEATURE_NOT_TOGGLEABLE), ("DISCOVERABLE_GUILD_VERIFICATION_LEVEL_TOO_LOW", DISCOVERABLE_GUILD_VERIFICATION_LEVEL_TOO_LOW), ("GUILD_ID_REQUIRED_FOR_SEARCH_INDEX", GUILD_ID_REQUIRED_FOR_SEARCH_INDEX), ("GUILD_ID_MUST_MATCH_REFERENCED_MESSAGE", GUILD_ID_MUST_MATCH_REFERENCED_MESSAGE), ("IMAGE_DIMENSIONS_OUT_OF_RANGE", IMAGE_DIMENSIONS_OUT_OF_RANGE), ("IMAGE_SIZE_EXCEEDS_LIMIT", IMAGE_SIZE_EXCEEDS_LIMIT), ("INTEGER_OUT_OF_INT64_RANGE", INTEGER_OUT_OF_INT64_RANGE), ("SNOWFLAKE_OUT_OF_RANGE", SNOWFLAKE_OUT_OF_RANGE), ("IMPLAUSIBLE_DATE_OF_BIRTH", IMPLAUSIBLE_DATE_OF_BIRTH), ("INVALID_ALLOWED_DOMAIN", INVALID_ALLOWED_DOMAIN), ("INVALID_AUDIT_LOG_REASON", INVALID_AUDIT_LOG_REASON), ("INVALID_BASE64_FORMAT", INVALID_BASE64_FORMAT), ("INVALID_CHANNEL_ID", INVALID_CHANNEL_ID), ("INVALID_CODE", INVALID_CODE), ("INVALID_DATE_OF_BIRTH_FORMAT", INVALID_DATE_OF_BIRTH_FORMAT), ("INVALID_EMAIL_ADDRESS", INVALID_EMAIL_ADDRESS), ("INVALID_EMAIL_FORMAT", INVALID_EMAIL_FORMAT), ("INVALID_EMAIL_LOCAL_PART", INVALID_EMAIL_LOCAL_PART), ("INVALID_EMAIL_OR_PASSWORD", INVALID_EMAIL_OR_PASSWORD), ("INVALID_EMAIL_TOKEN", INVALID_EMAIL_TOKEN), ("INVALID_LOGIN_OR_PASSWORD", INVALID_LOGIN_OR_PASSWORD), ("INSTANCE_ADDRESS_REQUIRED", INSTANCE_ADDRESS_REQUIRED), ("INVALID_FILE_FIELD_NAME", INVALID_FILE_FIELD_NAME), ("INVALID_FORMAT", INVALID_FORMAT), ("INVALID_IMAGE_FORMAT", INVALID_IMAGE_FORMAT), ("INVALID_INTEGER_FORMAT", INVALID_INTEGER_FORMAT), ("INVALID_SNOWFLAKE_FORMAT", INVALID_SNOWFLAKE_FORMAT), ("INVALID_ISO_TIMESTAMP", INVALID_ISO_TIMESTAMP), ("INVALID_JSON_IN_PAYLOAD_JSON", INVALID_JSON_IN_PAYLOAD_JSON), ("INVALID_MESSAGE_DATA", INVALID_MESSAGE_DATA), ("INVALID_MFA_CODE", INVALID_MFA_CODE), ("INVALID_OR_EXPIRED_AUTHORIZATION_TICKET", INVALID_OR_EXPIRED_AUTHORIZATION_TICKET), ("INVALID_OR_EXPIRED_AUTHORIZATION_TOKEN", INVALID_OR_EXPIRED_AUTHORIZATION_TOKEN), ("INVALID_OR_EXPIRED_RESET_TOKEN", INVALID_OR_EXPIRED_RESET_TOKEN), ("INVALID_OR_EXPIRED_REVERT_TOKEN", INVALID_OR_EXPIRED_REVERT_TOKEN), ("INVALID_OR_EXPIRED_SSO_STATE", INVALID_OR_EXPIRED_SSO_STATE), ("INVALID_OR_EXPIRED_TICKET", INVALID_OR_EXPIRED_TICKET), ("INVALID_OR_EXPIRED_VERIFICATION_TOKEN", INVALID_OR_EXPIRED_VERIFICATION_TOKEN), ("INVALID_OR_RESTRICTED_RTC_REGION", INVALID_OR_RESTRICTED_RTC_REGION), ("INVALID_PARENT_CHANNEL", INVALID_PARENT_CHANNEL), ("INVALID_PASSWORD", INVALID_PASSWORD), ("INVALID_PROOF_TOKEN", INVALID_PROOF_TOKEN), ("INVALID_RECOVERY_KEY", INVALID_RECOVERY_KEY), ("INVALID_ROLE_ID", INVALID_ROLE_ID), ("INVALID_RTC_REGION", INVALID_RTC_REGION), ("INVALID_SNOWFLAKE", INVALID_SNOWFLAKE), ("INVALID_SSO_AUTHORIZATION_CODE", INVALID_SSO_AUTHORIZATION_CODE), ("INVALID_SSO_TOKEN", INVALID_SSO_TOKEN), ("INVALID_TIMEOUT_VALUE", INVALID_TIMEOUT_VALUE), ("INVALID_TIMEZONE_IDENTIFIER", INVALID_TIMEZONE_IDENTIFIER), ("INVALID_TRUSTED_DOMAINS", INVALID_TRUSTED_DOMAINS), ("INVALID_URL_FORMAT", INVALID_URL_FORMAT), ("INVALID_URL_OR_ATTACHMENT_FORMAT", INVALID_URL_OR_ATTACHMENT_FORMAT), ("INVALID_VERIFICATION_CODE", INVALID_VERIFICATION_CODE), ("INVITE_SPLASH_REQUIRES_FEATURE", INVITE_SPLASH_REQUIRES_FEATURE), ("MEDIA_ALREADY_IN_FAVORITE_MEMES", MEDIA_ALREADY_IN_FAVORITE_MEMES), ("MAX_FAVORITE_MEME_TAGS_EXCEEDED", MAX_FAVORITE_MEME_TAGS_EXCEEDED), ("MESSAGE_HISTORY_CUTOFF_BEFORE_GUILD_CREATION", MESSAGE_HISTORY_CUTOFF_BEFORE_GUILD_CREATION), ("MESSAGE_HISTORY_CUTOFF_IN_FUTURE", MESSAGE_HISTORY_CUTOFF_IN_FUTURE), ("MESSAGE_IDS_CANNOT_BE_EMPTY", MESSAGE_IDS_CANNOT_BE_EMPTY), ("MESSAGE_SHRED_PREVIEW_CHANGED", MESSAGE_SHRED_PREVIEW_CHANGED), ("MESSAGES_ARRAY_REQUIRED_AND_NOT_EMPTY", MESSAGES_ARRAY_REQUIRED_AND_NOT_EMPTY), ("MESSAGES_WITH_SNAPSHOTS_CANNOT_BE_EDITED", MESSAGES_WITH_SNAPSHOTS_CANNOT_BE_EDITED), ("MODERATION_BASIS_REQUIRED", MODERATION_BASIS_REQUIRED), ("MULTIPLE_FILES_FOR_INDEX_NOT_ALLOWED", MULTIPLE_FILES_FOR_INDEX_NOT_ALLOWED), ("SEARCH_FILTER_NEEDS_MEMBERSHIP", SEARCH_FILTER_NEEDS_MEMBERSHIP), ("MUST_AGREE_TO_TOS_AND_PRIVACY_POLICY", MUST_AGREE_TO_TOS_AND_PRIVACY_POLICY), ("MUST_BE_MINIMUM_AGE", MUST_BE_MINIMUM_AGE), ("MUST_ENABLE_2FA_BEFORE_REQUIRING_FOR_MODS", MUST_ENABLE_2_FA_BEFORE_REQUIRING_FOR_MODS), ("MUST_HAVE_EMAIL_TO_CHANGE_IT", MUST_HAVE_EMAIL_TO_CHANGE_IT), ("MUST_START_SESSION_BEFORE_SENDING", MUST_START_SESSION_BEFORE_SENDING), ("NAME_EMPTY_AFTER_NORMALIZATION", NAME_EMPTY_AFTER_NORMALIZATION), ("NEW_EMAIL_MUST_BE_DIFFERENT", NEW_EMAIL_MUST_BE_DIFFERENT), ("NO_FILE_FOR_ATTACHMENT_METADATA", NO_FILE_FOR_ATTACHMENT_METADATA), ("NO_FILE_FOR_ATTACHMENT", NO_FILE_FOR_ATTACHMENT), ("NO_NEW_EMAIL_REQUESTED", NO_NEW_EMAIL_REQUESTED), ("NO_ORIGINAL_EMAIL_ON_RECORD", NO_ORIGINAL_EMAIL_ON_RECORD), ("NO_UPLOADED_PARTS_TO_FINALIZE", NO_UPLOADED_PARTS_TO_FINALIZE), ("NO_VALID_MEDIA_IN_MESSAGE", NO_VALID_MEDIA_IN_MESSAGE), ("NOT_A_VALID_UNICODE_EMOJI", NOT_A_VALID_UNICODE_EMOJI), ("ORIGINAL_EMAIL_ALREADY_VERIFIED", ORIGINAL_EMAIL_ALREADY_VERIFIED), ("ORIGINAL_EMAIL_MUST_BE_VERIFIED_FIRST", ORIGINAL_EMAIL_MUST_BE_VERIFIED_FIRST), ("ORIGINAL_VERIFICATION_NOT_REQUIRED", ORIGINAL_VERIFICATION_NOT_REQUIRED), ("PARENT_CHANNEL_NOT_IN_GUILD", PARENT_CHANNEL_NOT_IN_GUILD), ("PARENT_MUST_BE_CATEGORY", PARENT_MUST_BE_CATEGORY), ("PARSE_AND_USERS_OR_ROLES_CANNOT_BE_USED_TOGETHER", PARSE_AND_USERS_OR_ROLES_CANNOT_BE_USED_TOGETHER), ("PASSWORD_IS_TOO_COMMON", PASSWORD_IS_TOO_COMMON), ("PASSWORD_LENGTH_INVALID", PASSWORD_LENGTH_INVALID), ("PASSWORD_NOT_SET", PASSWORD_NOT_SET), ("PRECEDING_CHANNEL_MUST_SHARE_PARENT", PRECEDING_CHANNEL_MUST_SHARE_PARENT), ("PRECEDING_CHANNEL_NOT_IN_GUILD", PRECEDING_CHANNEL_NOT_IN_GUILD), ("PRONOUNS_CHANGED_TOO_MANY_TIMES", PRONOUNS_CHANGED_TOO_MANY_TIMES), ("RECIPIENT_IDS_CANNOT_BE_EMPTY", RECIPIENT_IDS_CANNOT_BE_EMPTY), ("REFERENCED_ATTACHMENT_NOT_FOUND", REFERENCED_ATTACHMENT_NOT_FOUND), ("REPORT_OUTCOME_INVALID", REPORT_OUTCOME_INVALID), ("ROLE_ICON_AND_EMOJI_EXCLUSIVE", ROLE_ICON_AND_EMOJI_EXCLUSIVE), ("ROLE_ICON_SOURCE_AND_ICON_EXCLUSIVE", ROLE_ICON_SOURCE_AND_ICON_EXCLUSIVE), ("SESSION_TIMEOUT", SESSION_TIMEOUT), ("SETUP_TOKEN_INVALID", SETUP_TOKEN_INVALID), ("SETUP_TOKEN_REQUIRED", SETUP_TOKEN_REQUIRED), ("SMTP_HOST_REQUIRED", SMTP_HOST_REQUIRED), ("SSO_ACCOUNT_LINKED_TO_ANOTHER_IDENTITY", SSO_ACCOUNT_LINKED_TO_ANOTHER_IDENTITY), ("SSO_ACCOUNT_LINK_REQUIRES_SIGN_IN", SSO_ACCOUNT_LINK_REQUIRES_SIGN_IN), ("SSO_DISCOVERY_FAILED", SSO_DISCOVERY_FAILED), ("SSO_EMAIL_NOT_VERIFIED", SSO_EMAIL_NOT_VERIFIED), ("SSO_IDENTITY_LINKED_TO_ANOTHER_ACCOUNT", SSO_IDENTITY_LINKED_TO_ANOTHER_ACCOUNT), ("SSO_IDENTITY_MISMATCH", SSO_IDENTITY_MISMATCH), ("SSO_ISSUER_CHANGE_HAS_IDENTITIES", SSO_ISSUER_CHANGE_HAS_IDENTITIES), ("SSO_ISSUER_REQUIRED", SSO_ISSUER_REQUIRED), ("SSO_MISCONFIGURED", SSO_MISCONFIGURED), ("SSO_PROVIDER_DID_NOT_RETURN_EMAIL", SSO_PROVIDER_DID_NOT_RETURN_EMAIL), ("SSO_TEST_CODE_MISSING_EMAIL", SSO_TEST_CODE_MISSING_EMAIL), ("SSO_UNABLE_TO_ALLOCATE_DISCRIMINATOR", SSO_UNABLE_TO_ALLOCATE_DISCRIMINATOR), ("SSO_USER_INFO_SIGNED_RESPONSE_UNSUPPORTED", SSO_USER_INFO_SIGNED_RESPONSE_UNSUPPORTED), ("STRING_LENGTH_EXACT", STRING_LENGTH_EXACT), ("STRING_LENGTH_INVALID", STRING_LENGTH_INVALID), ("SYSTEM_CHANNEL_MUST_BE_IN_GUILD", SYSTEM_CHANNEL_MUST_BE_IN_GUILD), ("SYSTEM_CHANNEL_MUST_BE_TEXT", SYSTEM_CHANNEL_MUST_BE_TEXT), ("TAG_ALREADY_TAKEN", TAG_ALREADY_TAKEN), ("THIS_VANITY_URL_IS_ALREADY_TAKEN", THIS_VANITY_URL_IS_ALREADY_TAKEN), ("TICKET_ALREADY_COMPLETED", TICKET_ALREADY_COMPLETED), ("TIMEOUT_CANNOT_EXCEED_365_DAYS", TIMEOUT_CANNOT_EXCEED_365_DAYS), ("TOTP_NOT_ENABLED", TOTP_NOT_ENABLED), ("TOO_LARGE", TOO_LARGE), ("TOO_MANY_EMBEDS", TOO_MANY_EMBEDS), ("POLL_ANSWERS_REQUIRED", POLL_ANSWERS_REQUIRED), ("DUPLICATE_POLL_ANSWER_IDS_NOT_ALLOWED", DUPLICATE_POLL_ANSWER_IDS_NOT_ALLOWED), ("TOO_MANY_POLL_ANSWERS", TOO_MANY_POLL_ANSWERS), ("POLL_DURATION_OUT_OF_RANGE", POLL_DURATION_OUT_OF_RANGE), ("POLL_LAYOUT_TYPE_INVALID", POLL_LAYOUT_TYPE_INVALID), ("POLL_QUESTION_TOO_LONG", POLL_QUESTION_TOO_LONG), ("POLL_ANSWER_TOO_LONG", POLL_ANSWER_TOO_LONG), ("TOO_MANY_FILES", TOO_MANY_FILES), ("TOO_MANY_USERS_WITH_THIS_USERNAME", TOO_MANY_USERS_WITH_THIS_USERNAME), ("TOO_MANY_USERS_WITH_USERNAME_TRY_DIFFERENT", TOO_MANY_USERS_WITH_USERNAME_TRY_DIFFERENT), ("UNCLAIMED_ACCOUNTS_CAN_ONLY_SET_EMAIL_VIA_TOKEN", UNCLAIMED_ACCOUNTS_CAN_ONLY_SET_EMAIL_VIA_TOKEN), ("UNRESOLVED_ATTACHMENT_URL", UNRESOLVED_ATTACHMENT_URL), ("UPLOADED_ATTACHMENT_NOT_FOUND", UPLOADED_ATTACHMENT_NOT_FOUND), ("UPLOADED_PARTS_MISSING", UPLOADED_PARTS_MISSING), ("URL_HOSTNAME_NOT_RESOLVABLE", URL_HOSTNAME_NOT_RESOLVABLE), ("URL_LENGTH_INVALID", URL_LENGTH_INVALID), ("URL_MUST_USE_HTTPS", URL_MUST_USE_HTTPS), ("URL_NOT_PUBLICLY_ROUTABLE", URL_NOT_PUBLICLY_ROUTABLE), ("USER_DOES_NOT_HAVE_AN_EMAIL_ADDRESS", USER_DOES_NOT_HAVE_AN_EMAIL_ADDRESS), ("USER_IS_NOT_BANNED", USER_IS_NOT_BANNED), ("USER_MUST_BE_A_BOT_TO_BE_MARKED_AS_A_SYSTEM_USER", USER_MUST_BE_A_BOT_TO_BE_MARKED_AS_A_SYSTEM_USER), ("USER_NOT_IN_CHANNEL", USER_NOT_IN_CHANNEL), ("USERNAME_ALREADY_TAKEN", USERNAME_ALREADY_TAKEN), ("USERNAME_CANNOT_CONTAIN_RESERVED_TERMS", USERNAME_CANNOT_CONTAIN_RESERVED_TERMS), ("USERNAME_CHANGED_TOO_MANY_TIMES", USERNAME_CHANGED_TOO_MANY_TIMES), ("USERNAME_INVALID_CHARACTERS", USERNAME_INVALID_CHARACTERS), ("USERNAME_LENGTH_INVALID", USERNAME_LENGTH_INVALID), ("USERNAME_RESERVED_VALUE", USERNAME_RESERVED_VALUE), ("VALUE_MUST_BE_INTEGER_IN_RANGE", VALUE_MUST_BE_INTEGER_IN_RANGE), ("VOICE_ACTIVITY_SHARING_ON_COOLDOWN", VOICE_ACTIVITY_SHARING_ON_COOLDOWN), ("VANITY_URL_CODE_ALREADY_TAKEN", VANITY_URL_CODE_ALREADY_TAKEN), ("VANITY_URL_CODE_CANNOT_CONTAIN_FLUXER", VANITY_URL_CODE_CANNOT_CONTAIN_FLUXER), ("VANITY_URL_CODE_LENGTH_INVALID", VANITY_URL_CODE_LENGTH_INVALID), ("VANITY_URL_INVALID_CHARACTERS", VANITY_URL_INVALID_CHARACTERS), ("VANITY_URL_REQUIRES_FEATURE", VANITY_URL_REQUIRES_FEATURE), ("VERIFICATION_CODE_EXPIRED", VERIFICATION_CODE_EXPIRED), ("VERIFICATION_CODE_NOT_ISSUED", VERIFICATION_CODE_NOT_ISSUED), ("VISIONARY_REQUIRED_FOR_DISCRIMINATOR", VISIONARY_REQUIRED_FOR_DISCRIMINATOR), ("BOT_DISCRIMINATOR_CANNOT_BE_CHANGED", BOT_DISCRIMINATOR_CANNOT_BE_CHANGED), ("BOT_SEARCH_SCOPE_UNAVAILABLE", BOT_SEARCH_SCOPE_UNAVAILABLE), ("VOICE_CHANNELS_CANNOT_BE_ABOVE_TEXT_CHANNELS", VOICE_CHANNELS_CANNOT_BE_ABOVE_TEXT_CHANNELS), ("WEBHOOK_NAME_LENGTH_INVALID", WEBHOOK_NAME_LENGTH_INVALID), ("ENTRANCE_SOUND_INVALID_FORMAT", ENTRANCE_SOUND_INVALID_FORMAT), ("ENTRANCE_SOUND_DURATION_EXCEEDS_LIMIT", ENTRANCE_SOUND_DURATION_EXCEEDS_LIMIT), ("ENTRANCE_SOUND_SIZE_EXCEEDS_LIMIT", ENTRANCE_SOUND_SIZE_EXCEEDS_LIMIT), ("ENTRANCE_SOUND_QUOTA_REACHED", ENTRANCE_SOUND_QUOTA_REACHED), ("ENTRANCE_SOUND_NAME_LENGTH_INVALID", ENTRANCE_SOUND_NAME_LENGTH_INVALID), ("ENTRANCE_SOUND_NOT_FOUND", ENTRANCE_SOUND_NOT_FOUND), ("ENTRANCE_SOUND_INVALID_SCOPE", ENTRANCE_SOUND_INVALID_SCOPE)];
    }
}

/// `packages/constants/src/VoiceMessageConstants.ts`
pub mod voice_message_constants {
    pub const VOICE_MESSAGE_HOLD_TOOLTIP_DURATION_MS: u32 = 2000;
    pub const VOICE_MESSAGE_LOCK_DRAG_MAX_HORIZONTAL_DELTA_PX: u32 = 96;
    pub const VOICE_MESSAGE_LOCK_DRAG_MIN_VERTICAL_DELTA_PX: u32 = 52;
    pub const VOICE_MESSAGE_MIN_SEND_DURATION_MS: u32 = 500;
    pub const VOICE_MESSAGE_RECORDING_TICK_MS: u32 = 120;
    pub const VOICE_MESSAGE_WAVEFORM_BAR_COUNT: u32 = 24;
    pub const VOICE_MESSAGE_WAVEFORM_UPDATE_INTERVAL_MS: u32 = 70;
}

// Tables with another shape, carried over by hand where they are needed:
// AssetFormatPolicy.ts: ASSET_FORMAT_POLICY
// DiscoveryConstants.ts: DiscoverySupportedLanguages
// EnforcementReasons.ts: ENFORCEMENT_REASONS
// EnforcementReasons.ts: ENFORCEMENT_RULES
// GiftCodeConstants.ts: GIFT_CODE_DURATION_TYPE_DEFINITIONS
// LimitConfigMetadata.ts: LIMIT_KEY_METADATA
// LimitTierPerks.ts: LIMIT_TIER_PERKS
// Locales.ts: REGIONAL_FORMAT_PATTERN
// PolicyConstants.ts: PRIVACY_POLICY_LAST_UPDATED
// PolicyConstants.ts: TERMS_OF_SERVICE_LAST_UPDATED
