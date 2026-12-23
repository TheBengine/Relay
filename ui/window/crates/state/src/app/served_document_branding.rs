// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/state/ServedDocumentBranding.ts

use super::product_constants::PRODUCT_NAME;
use base::Str;
use std::cell::OnceCell;

/// What the page itself said before the server was asked.
#[derive(Clone, Debug, PartialEq)]
pub struct ServedDocumentBranding {
    pub product_name: Str,
    pub theme_color: Option<Str>,
    pub custom_css: Option<Str>,
}

fn read_served_document_branding() -> ServedDocumentBranding {
    let document = view::dom::document();
    let trimmed = |text: Option<String>| text.map(|text| text.trim().to_string()).filter(|text| !text.is_empty()).map(Str::from);
    let meta = document.query_selector("head meta[name=\"apple-mobile-web-app-title\"]:not([data-fluxer-branding])").ok().flatten();
    let color = document.get_element_by_id("fluxer-instance-theme-color");
    let css = document.get_element_by_id("fluxer-instance-custom-css");
    ServedDocumentBranding {
        product_name: trimmed(meta.and_then(|meta| meta.get_attribute("content"))).unwrap_or(Str::Static(PRODUCT_NAME)),
        theme_color: trimmed(color.and_then(|style| style.get_attribute("data-color"))),
        custom_css: trimmed(css.and_then(|style| style.text_content())),
    }
}

pub fn get_served_document_branding() -> ServedDocumentBranding {
    thread_local! {
        static SERVED: OnceCell<ServedDocumentBranding> = const { OnceCell::new() };
    }
    SERVED.with(|served| served.get_or_init(read_served_document_branding).clone())
}
