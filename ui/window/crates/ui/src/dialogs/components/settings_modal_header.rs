// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/components/SettingsModalHeader.tsx

// Without the button that copies a link to the page (`relayOffers('page_links')` is false).

use crate::dialogs::shared::{UnsavedChangesBannerContent, UnsavedChangesBannerDataFlx};
use crate::motion::{self, AnimatePresence, PresenceMode, Transition};
use crate::state::TabData;
use crate::toast::use_toast_anchor;
use base::tr;
use css::{NativeDragRegion as drag_styles, SettingsModalHeader as styles, SettingsModalLayout as layout_styles};
use icons::{Weight, XIcon};
use ui_base::accessibility::accessibility;
use ui_base::target;
use view::prelude::*;

#[component]
pub fn SettingsModalHeader(title: Node, show_unsaved_banner: bool, flash_banner: bool, tab_data: TabData, on_close: Callback) -> Node {
    let header_ref = use_ref(|| None::<HtmlElement>);
    use_toast_anchor(header_ref);
    let still = accessibility().use_reduced_motion();
    let background = show_unsaved_banner.then_some(if flash_banner { "var(--status-danger)" } else { "var(--background-primary)" });
    let hidden = || target! { "opacity" => if still { 1 } else { 0 } };
    let transition = || if still { Transition::none() } else { Transition::tween(0.25).ease(motion::Ease::EaseOut) };
    let shown = if show_unsaved_banner {
        jsx! {
            <motion::Div key="banner" initial={hidden()} animate={target! { "opacity" => 1 }} exit={hidden()} transition={transition()}
                className={styles::bannerContent} data-flx="app.settings-modal-header.banner-content">
                <UnsavedChangesBannerContent
                    tabData={tab_data}
                    textContainerClassName={styles::bannerTextContainer}
                    textClassName={cx![styles::bannerText, if flash_banner { styles::bannerTextFlash } else { styles::bannerTextNormal }]}
                    actionsClassName={styles::bannerActions}
                    data_flx={UnsavedChangesBannerDataFlx {
                        text_container: "app.settings-modal-header.banner-text-container",
                        text: "app.settings-modal-header.banner-text",
                        actions: "app.settings-modal-header.banner-actions",
                        reset_button: "app.settings-modal-header.button.reset",
                        save_button: "app.settings-modal-header.button.save",
                    }}
                />
            </motion::Div>
        }
    } else {
        jsx! {
            <motion::Div key="title" initial={hidden()} animate={target! { "opacity" => 1 }} exit={hidden()} transition={transition()}
                className={styles::titleContent} data-flx="app.settings-modal-header.title-content">
                <div className={styles::titleWrapper} data-flx="app.settings-modal-header.title-wrapper">
                    <h1 className={styles::title} data-flx="app.settings-modal-header.title">{title}</h1>
                </div>
                <button type="button" aria-label={tr!("Close")} onClick={move || on_close.run()}
                    className={layout_styles::closeButton} data-flx="app.settings-modal-header.button.close">
                    <XIcon weight={Weight::Bold} className={styles::icon} data-flx="app.settings-modal-header.icon" />
                </button>
            </motion::Div>
        }
    };
    jsx! {
        <div ref={header_ref} className={cx![layout_styles::desktopHeader, styles::headerTransition, drag_styles::nativeDragRegion]}
            style={style! { "transition-duration" => if still { "0ms" } else { "200ms" }, "background-color" => background }}
            data-flx="app.native-drag-region.native-drag-region-inner.native-drag-region">
            <AnimatePresence mode={PresenceMode::Wait}>{shown}</AnimatePresence>
        </div>
    }
}
