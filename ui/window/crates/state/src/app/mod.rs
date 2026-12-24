// SPDX-License-Identifier: AGPL-3.0-or-later

pub mod account_identity_features;
pub mod active_instance_product_name;
pub mod app_constants;
pub mod app_shell_presentation_policy;
pub mod audit_log_constants;
pub mod client_readiness;
pub mod config;
pub mod discovery_features;
pub mod downloads_store;
pub mod endpoints;
pub mod geo_ip;
pub mod global_limits;
pub mod help_center_constants;
pub mod hosted_media;
pub mod i18n_display_constants;
pub mod initialization;
pub mod instance_brand_style;
pub mod instance_snapshot_store;
pub mod limit_context;
pub mod limit_resolver_adapter;
pub mod limit_utils;
pub mod network_origin;
pub mod product_constants;
pub mod report_flow_commands;
pub mod resettable_states;
pub mod runtime_config;
pub mod runtime_config_effects;
pub mod runtime_config_snapshot;
pub mod runtime_crash;
pub mod runtime_document_branding;
pub mod served_document_branding;
pub mod time_window_presets;
pub mod updater;
pub mod user_limits;
pub mod web_update_host;

#[cfg(test)]
mod random_texts;
