// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/pickers/gif/GifPickerHeader.tsx

use super::gif_picker_state_machine::View;
use super::gif_picker_view::Store;
use crate::channel::shared::picker_search_input::PickerSearchInput;
use base::tr;
use css::{DirectionalIcons, GifPicker as styles};
use icons::{ArrowLeftIcon, DownloadSimpleIcon, UploadSimpleIcon, Weight};
use state::runtime_config;
use ui_base::focus_ring::{FocusRing, Offset};
use ui_base::theme::rem_from_px;
use ui_base::tooltip::{Tooltip, TooltipPosition};
use view::prelude::*;

/// `on_import` and `on_export` are given together, where the favorites are the person's own.
#[component]
pub fn GifPickerHeader(
    store: Store,
    input_ref: Ref<Option<HtmlElement>>,
    on_import: Option<Callback>,
    on_export: Option<Callback>,
    can_export: bool,
) -> Node {
    let machine = store.machine();
    let term = machine.search_term().clone();
    if machine.view() == View::Default {
        let key_down = with!((store) move |event: KeyboardEvent| {
            if !event.is_composing() && event.key() == "Enter" {
                event.prevent_default();
                store.flush_search();
            }
        });
        let name = runtime_config().gif_provider_display_name();
        return jsx! {
            <PickerSearchInput value={term.clone()} onChange={with!((store) move |term: Str| store.set_search_term(&term))}
                placeholder={tr!("Search {gifProviderName}", gifProviderName = name)} inputRef={input_ref}
                showBackButton={!term.trim().is_empty()} onBackButtonClick={with!((store) move || store.set_search_term(""))}
                onKeyDown={key_down} />
        };
    }
    let title = if machine.view() == View::Trending { tr!("Trending GIFs") } else { tr!("Favourite GIFs") };
    let import = on_import.map(|on_import| jsx! {
        <Tooltip text={tr!("Import GIFs")} position={TooltipPosition::Top}>
            <FocusRing offset={Offset::all(-2.0)}>
                <button type="button" className={styles::searchBarBackButton} onClick={on_import} aria-label={tr!("Import GIFs")}
                    data-flx="channel.pickers.gif.gif-picker-header.search-bar-back-button.open-import">
                    <UploadSimpleIcon size={20} weight={Weight::Regular}
                        data-flx="channel.pickers.gif.gif-picker-header.upload-simple-icon" />
                </button>
            </FocusRing>
        </Tooltip>
    });
    let export = on_export.map(|on_export| jsx! {
        <Tooltip text={tr!("Export GIF URLs")} position={TooltipPosition::Top}>
            <FocusRing offset={Offset::all(-2.0)}>
                <button type="button" className={styles::searchBarBackButton} onClick={on_export} disabled={!can_export}
                    aria-label={tr!("Export GIF URLs")}
                    data-flx="channel.pickers.gif.gif-picker-header.search-bar-back-button.export-favorites">
                    <DownloadSimpleIcon size={20} weight={Weight::Regular}
                        data-flx="channel.pickers.gif.gif-picker-header.download-simple-icon" />
                </button>
            </FocusRing>
        </Tooltip>
    });
    let actions = (machine.view() == View::Favorites && import.is_some()).then(|| jsx! {
        <div className={styles::searchBarActions} data-flx="channel.pickers.gif.gif-picker-header.actions">{import}{export}</div>
    });
    jsx! {
        <div className={styles::searchBarContainer} data-flx="channel.pickers.gif.gif-picker-header.search-bar-container">
            <div className={styles::searchBarTitleWrapper}
                data-flx="channel.pickers.gif.gif-picker-header.search-bar-title-wrapper">
                <div className={styles::searchBarTitleLeft} data-flx="channel.pickers.gif.gif-picker-header.search-bar-title-left">
                    <FocusRing offset={Offset::all(-2.0)}>
                        <button type="button" className={styles::searchBarBackButton}
                            onClick={move || store.go_to_default_view()} aria-label={tr!("Back to GIF categories")}
                            data-flx="channel.pickers.gif.gif-picker-header.search-bar-back-button.go-to-default-view">
                            <ArrowLeftIcon size={rem_from_px(20.0)} weight={Weight::Regular} className={DirectionalIcons::mirrored}
                                data-flx="channel.pickers.gif.gif-picker-header.arrow-left-icon" />
                        </button>
                    </FocusRing>
                    <div className={styles::searchBarTitle} data-flx="channel.pickers.gif.gif-picker-header.search-bar-title">
                        {title}
                    </div>
                </div>
                {actions}
            </div>
        </div>
    }
}
