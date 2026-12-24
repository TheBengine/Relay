// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme/components/modals/ThemeAcceptModal.tsx
// with features/theme/commands/ThemeCommands.tsx

//! Someone else's quick CSS, to look at and take over.

use crate::account_labels;
use base::{texts, tr};
use css::ThemeAcceptModal as styles;
use markdown::highlight::use_highlighted_html;
use state::runtime_config;
use ui::commands::{modal_commands, toast_commands};
use ui::components::copy_button::CopyButton;
use ui::dialogs::alerts::show_generic_error_modal;
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant};
use ui_base::theme::{gate_theme_css, set_custom_theme_css, ThemeCssGatePolicy};
use view::prelude::*;
use wasm_bindgen_futures::JsFuture;

#[derive(Clone, PartialEq)]
enum Fetched {
    Loading,
    Failed,
    Ready(Str),
}

async fn fetch_theme(url: Option<String>) -> Option<Str> {
    let response = JsFuture::from(dom::window().fetch_with_str(&url?)).await.ok()?;
    let response: web::Response = response.unchecked_into();
    let text = JsFuture::from(response.text().ok().filter(|_| response.ok())?).await.ok()?;
    Some(text.as_string()?.into())
}

#[component]
fn ThemeAcceptModal(theme_id: Str) -> Node {
    let theme = use_state(|| Fetched::Loading);
    let is_applied = use_state(|| false);
    let media_endpoint = runtime_config().media_endpoint();
    let url = theme_css_url(&media_endpoint, &theme_id);
    use_effect(url.clone(), move || {
        theme.set(Fetched::Loading);
        view::spawn(async move { theme.set(fetch_theme(url).await.map_or(Fetched::Failed, Fetched::Ready)) });
    });
    let css = match theme.get() {
        Fetched::Ready(css) => css,
        _ => Str::default(),
    };
    let highlighted = use_highlighted_html(Some("css".into()), css.clone());
    let blocked = use_memo((css.clone(), media_endpoint.clone()), || {
        gate_theme_css(&css, &ThemeCssGatePolicy { media_endpoint, ..Default::default() }).blocked.len()
    });
    let code = match theme.get() {
        Fetched::Loading => jsx! {
            <span className={styles::loadingText} data-flx="theme.theme-accept-modal.render-code-content.loading-text">
                {crate::said(tr!("Loading theme…"))}
            </span>
        },
        Fetched::Failed => jsx! {
            <span className={styles::errorText} data-flx="theme.theme-accept-modal.render-code-content.error-text">
                {tr!("We couldn't read this theme. It may be corrupted or invalid.")}
            </span>
        },
        Fetched::Ready(css) if css.is_empty() => Node::Empty,
        Fetched::Ready(_) => jsx! {
            <code className={styles::hljs} dangerouslySetInnerHTML={highlighted}
                data-flx="theme.theme-accept-modal.render-code-content.hljs" />
        },
    };
    let apply = with!((css) move || {
        if css.is_empty() {
            return show_generic_error_modal(None, tr!("This theme is still loading."));
        }
        set_custom_theme_css(Some(css.clone()));
        toast_commands::success(tr!("Theme applied successfully."));
        is_applied.set(true);
    });
    let open_themes = || {
        modal_commands::pop();
        crate::themes::commands::open_themes_settings();
    };
    let buttons = if is_applied.get() {
        jsx! {
            <>
                <Button variant={ButtonVariant::Secondary} onClick={modal_commands::pop} data-flx="theme.theme-accept-modal.button.done">
                    {crate::said(texts::DONE)}
                </Button>
                <Button onClick={open_themes} data-flx="theme.theme-accept-modal.button.open-in-themes">{tr!("Open in Themes")}</Button>
            </>
        }
    } else {
        let is_ready = matches!(theme.get(), Fetched::Ready(_));
        jsx! {
            <>
                <Button variant={ButtonVariant::Secondary} onClick={modal_commands::pop} data-flx="theme.theme-accept-modal.button.dismiss">
                    {crate::said(texts::CANCEL)}
                </Button>
                <Button onClick={apply} disabled={!is_ready} data-flx="theme.theme-accept-modal.button.apply">
                    {crate::said(tr!("Apply"))}
                </Button>
            </>
        }
    };
    let (username, instance) = account_labels();
    jsx! {
        <modal::Root size={ModalSize::Medium} data-flx="theme.theme-accept-modal.modal-root">
            <modal::Header title={crate::said(tr!("Import theme"))} data-flx="theme.theme-accept-modal.modal-header" />
            <modal::Content noPadding className={styles::content} data-flx="theme.theme-accept-modal.content">
                <p className={styles::description} data-flx="theme.theme-accept-modal.description">
                    {tr!("This replaces the quick CSS for {username} on {instanceName}.", username = username, instanceName = instance)}
                </p>
                {(blocked > 0).then(|| jsx! {
                    <p className={styles::description} data-flx="theme.theme-accept-modal.blocked-files">
                        {tr!("Relay won't load {count, plural, one {# file} other {# files}} that this theme links to on other sites.", count = blocked)}
                    </p>
                })}
                <div className={styles::codeContainer} data-flx="theme.theme-accept-modal.code-container">
                    <CopyButton value={&css} label={tr!("Copy code")} className={styles::codeActions}
                        visibleClassName={styles::codeActionsVisible} buttonClassName={styles::copyButton}
                        iconClassName={styles::copyIcon} disabled={css.is_empty()} />
                    <pre className={styles::pre} data-flx="theme.theme-accept-modal.pre">{code}</pre>
                </div>
            </modal::Content>
            <modal::Footer className={styles::footer} data-flx="theme.theme-accept-modal.footer">{buttons}</modal::Footer>
        </modal::Root>
    }
}

pub fn open_shared_theme(theme_id: Str) {
    if theme_id.is_empty() {
        return show_generic_error_modal(None, tr!("This theme link is missing data."));
    }
    let key = format!("theme-accept-{theme_id}");
    modal_commands::push_with_key(move || jsx! { <ThemeAcceptModal themeId={&theme_id} /> }, key);
}

/// Where the CSS of a shared theme stands on the instance's media server: buildThemeCssUrl of ThemeUtils.ts.
fn theme_css_url(media_endpoint: &str, theme_id: &str) -> Option<String> {
    let base = media_endpoint.strip_suffix('/').unwrap_or(media_endpoint);
    (!media_endpoint.is_empty()).then(|| format!("{base}/themes/{theme_id}.css"))
}
