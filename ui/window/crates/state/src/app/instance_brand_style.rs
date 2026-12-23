// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/state/InstanceBrandStyle.ts

use super::runtime_config::runtime_config;
use super::served_document_branding::get_served_document_branding;
use base::Str;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct InstanceBrandStyle {
    pub theme_color: Option<Str>,
    pub custom_css: Option<Str>,
}

pub fn get_instance_brand_style() -> InstanceBrandStyle {
    let Some(snapshot) = runtime_config().get_snapshot_or_null() else {
        let served = get_served_document_branding();
        return InstanceBrandStyle { theme_color: served.theme_color, custom_css: served.custom_css };
    };
    if !snapshot.features.self_hosted {
        return InstanceBrandStyle::default();
    }
    let branding = &snapshot.app_public.branding;
    InstanceBrandStyle { theme_color: branding.theme_color.clone(), custom_css: branding.custom_css.clone() }
}
