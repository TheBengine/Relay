// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/shared/ExternalLink.tsx and the web part of ui/utils/NativeUtils.ts

use css::ExternalLink as styles;
use ui_base::focus_ring::FocusRing;
use view::prelude::*;

/// `openExternalUrl`, without what signed attachments add.
pub fn open_external_url(url: &str) {
    const BLOCKED: [&str; 8] =
        ["file:", "javascript:", "vbscript:", "data:", "about:", "chrome:", "ms-cxh:", "ms-cxh-full:"];
    let Ok(url) = web::Url::new(url.trim()) else { return };
    if !BLOCKED.contains(&url.protocol().as_str()) {
        let _ = dom::window().open_with_url_and_target_and_features(&url.href(), "_blank", "noopener,noreferrer");
    }
}

#[component]
pub fn ExternalLink(href: Str, children: Node, class_name: Option<Str>, #[rest] rest: Attrs) -> Node {
    let link = use_ref(|| None::<HtmlElement>);
    let open = |button: i16| {
        let href = href.clone();
        move |event: MouseEvent| {
            if event.button() == button {
                event.prevent_default();
                event.stop_propagation();
                open_external_url(&href);
            }
        }
    };
    jsx! {
        <FocusRing ringTarget={link}>
            <a ref={link} href={&href} target="_blank" rel="noopener noreferrer" className={cx![styles::externalLink, class_name]}
                onClick={open(0)} onAuxClick={open(1)} data-flx="app.external-link.external-link.click" {..rest}>
                {children}
            </a>
        </FocusRing>
    }
}
