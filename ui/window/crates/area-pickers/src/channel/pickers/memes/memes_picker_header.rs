// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/pickers/memes/MemesPickerHeader.tsx

use super::media_format::ContentType;
use crate::channel::shared::picker_search_input::PickerSearchInput;
use base::tr;
use css::MemesPicker as styles;
use icons::{GifIcon, Icon, IconRef, ImageIcon, MusicNoteIcon, VideoCameraIcon};
use view::prelude::*;

const FILTERS: [(ContentType, &str, Option<(IconRef, &str)>); 5] = [
    (ContentType::All, "All", None),
    (
        ContentType::Image,
        "Images",
        Some((ImageIcon::ICON, "channel.pickers.memes.memes-picker-header.filter-pill-icon")),
    ),
    (
        ContentType::Video,
        "Videos",
        Some((VideoCameraIcon::ICON, "channel.pickers.memes.memes-picker-header.filter-pill-icon--2")),
    ),
    (
        ContentType::Audio,
        "Audio",
        Some((MusicNoteIcon::ICON, "channel.pickers.memes.memes-picker-header.filter-pill-icon--3")),
    ),
    (ContentType::Gif, "GIFs", Some((GifIcon::ICON, "channel.pickers.memes.memes-picker-header.filter-pill-icon--4"))),
];

#[component]
pub fn MemesPickerHeader(
    search_term: Str,
    on_search_term_change: Callback<Str>,
    on_clear_search: Callback,
    selected_filter: ContentType,
    on_filter_change: Callback<ContentType>,
    input_ref: Ref<Option<HtmlElement>>,
) -> Node {
    let pills = FILTERS.into_iter().enumerate().map(|(index, (filter, label, icon))| {
        let is_active = selected_filter == filter;
        jsx! {
            <button key={index} type="button" onClick={with!((on_filter_change) move || on_filter_change.call(filter))}
                aria-pressed={if is_active { "true" } else { "false" }}
                className={cx![styles::filterPill, (is_active, styles::filterPillActive)]}
                data-flx="channel.pickers.memes.memes-picker-header.filter-pill.filter-change.button">
                {icon.map(|(icon, flx)| jsx! { <Icon icon={icon} className={styles::filterPillIcon} data-flx={flx} /> })}
                {label}
            </button>
        }
    });
    jsx! {
        <div className={styles::headerContainer} data-flx="channel.pickers.memes.memes-picker-header.header-container">
            <PickerSearchInput value={search_term.clone()} onChange={on_search_term_change} placeholder={tr!("Search saved media")}
                inputRef={input_ref} showBackButton={!search_term.is_empty()} onBackButtonClick={on_clear_search} />
            <div className={styles::filterList} data-flx="channel.pickers.memes.memes-picker-header.filter-list">
                {pills.collect::<Vec<_>>()}
            </div>
        </div>
    }
}
