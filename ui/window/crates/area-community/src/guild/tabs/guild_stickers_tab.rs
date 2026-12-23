// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/modals/guild_tabs/{GuildStickersTab.tsx,GuildStickersTabScrollSurface.ts}

use super::guild_expressions::{use_expressions, FetchStatus};
use crate::expressions::contain_image::can_use_file;
use crate::expressions::add_guild_sticker_modal::AddGuildStickerModal;
use crate::expressions::upload_area::{UploadDropZone, UploadSlotInfo};
use crate::said;
use base::rules::assets::Asset;
use base::wire::Sticker;
use base::{texts, tr, Id};
use css::GuildStickersTab as styles;
use icons::{MagnifyingGlassIcon, WarningCircleIcon, Weight};
use shared::expressions::file_picker::open_file_picker;
use shared::expressions::sticker_grid_item::StickerGridItem;
use shared::expressions::upload::unsupported_file_type;
use shared::match_sorter::match_sorter;
use shared::messaging::use_near_viewport::{ScrollSurfaceResolver, NEAR_VIEWPORT_SURFACE};
use state::emoji::emoji_sticker_layout::{emoji_sticker_layout, StickerViewMode};
use state::expressions::guild_sticker::GuildSticker;
use state::guilds;
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::components::form::Input;
use ui::components::spinner::Spinner;
use ui::dialogs::alerts::show_generic_error_modal;
use ui::dialogs::shared::{StatusAction, StatusSlate};
use ui::dialogs::ConfirmModal;
use ui_base::theme::rem_from_px;
use view::prelude::*;
use web::{Element, File};

/// The nearest element around this one that scrolls.
fn resolve_enclosing_scroll_surface(node: Option<Element>) -> Option<Element> {
    let mut candidate = node?.parent_element();
    while let Some(element) = candidate {
        let style = dom::window().get_computed_style(&element).ok()??;
        let scrolls = |property| matches!(style.get_property_value(property).as_deref(), Ok("auto" | "scroll" | "overlay"));
        if scrolls("overflow-y") || scrolls("overflow") {
            return Some(element);
        }
        candidate = element.parent_element();
    }
    None
}

async fn add_sticker(guild_id: Id, file: File, on_success: Callback) {
    if can_use_file(&file).await {
        modal_commands::push(move || jsx! { <AddGuildStickerModal guildId={guild_id} file={file.clone()} onSuccess={on_success.clone()} /> });
    } else {
        modal_commands::push(|| jsx! { <ConfirmModal title={tr!("Unsupported sticker file")} description={unsupported_file_type()} /> });
    }
}

#[component]
pub fn GuildStickersTab(guild_id: Id) -> Node {
    let stickers = use_expressions::<Sticker>(guild_id);
    let search_query = use_state(Str::default);
    let grid = use_ref(|| None::<Element>);
    let resolve: ScrollSurfaceResolver = use_callback((), move |()| resolve_enclosing_scroll_surface(grid.get()));
    let Some(guild) = guilds().get_guild(guild_id) else { return Node::Empty };
    let max_stickers = guild.max_stickers();
    let all = stickers.list.get();
    let count = all.len();
    let refresh = Callback::new({
        let fetch = stickers.fetch.clone();
        move |()| view::spawn(fetch.call(()))
    });
    let has_room = move || {
        let has_room = (count as f64) < max_stickers;
        if !has_room {
            show_generic_error_modal(
                Some(tr!("No sticker slots available")),
                tr!("You can't add more stickers. Delete some existing stickers to make room."),
            );
        }
        has_room
    };
    let pick = with!((refresh) move || {
        if has_room() {
            let refresh = refresh.clone();
            view::spawn(async move {
                if let Some(file) = open_file_picker(&Asset::Sticker.accept(true), false).await.into_iter().next() {
                    add_sticker(guild_id, file, refresh).await;
                }
            });
        }
    });
    let drop = with!((refresh) move |files: Vec<File>| {
        if let Some(file) = files.into_iter().next().filter(|_| has_room()) {
            view::spawn(add_sticker(guild_id, file, refresh.clone()));
        }
    });
    let query = search_query.get();
    let found = if query.is_empty() { all } else { match_sorter(all, &query, |sticker| vec![sticker.name.clone()]) };
    let view_mode = emoji_sticker_layout().get_sticker_view_mode();
    let mode_button = |mode: StickerViewMode, label: Str, data_flx: &'static str| jsx! {
        <button type="button" onClick={move || emoji_sticker_layout().set_sticker_view_mode(mode)}
            className={cx![styles::viewToggleButton, (view_mode == mode, styles::viewToggleButtonActive)]} aria-pressed={view_mode == mode} data-flx={data_flx}>
            {said(label)}
        </button>
    };
    let status = stickers.status.get();
    let is_empty = found.is_empty();
    let items: Vec<Node> = found.into_iter().map(|sticker| {
        let (id, can_modify) = (sticker.id, stickers.can_modify(sticker.user.value()));
        jsx! { <StickerGridItem key={id} sticker={Rc::new(GuildSticker::new(guild_id, &sticker))} canModify={can_modify} onUpdate={refresh.clone()} /> }
    }).collect();
    let density = if view_mode == StickerViewMode::Compact { styles::compactGrid } else { styles::cozyGrid };
    jsx! {
        <div className={styles::container} data-flx="guild.guild-tabs.guild-stickers-tab.container">
            <div className={styles::controls} data-flx="guild.guild-tabs.guild-stickers-tab.controls">
                <Input type="text" placeholder={tr!("Search stickers")} value={&query} onChange={move |event: AnyEvent| search_query.set(event.value().into())}
                    leftIcon={jsx! { <MagnifyingGlassIcon size={rem_from_px(16.0)} weight={Weight::Bold} data-flx="guild.guild-tabs.guild-stickers-tab.magnifying-glass-icon" /> }}
                    className={styles::searchInput} data-flx="guild.guild-tabs.guild-stickers-tab.search-input.set-search-query.text" />
                <div className={styles::viewToggle} role="group" aria-label={tr!("Sticker density")} data-flx="guild.guild-tabs.guild-stickers-tab.view-toggle">
                    {mode_button(StickerViewMode::Cozy, tr!("Cosy"), "guild.guild-tabs.guild-stickers-tab.view-toggle-button.set-sticker-view-mode")}
                    {mode_button(StickerViewMode::Compact, tr!("Compact"), "guild.guild-tabs.guild-stickers-tab.view-toggle-button.set-sticker-view-mode--2")}
                </div>
            </div>
            {stickers.can_create.then(|| jsx! {
                <>
                    <UploadSlotInfo title={said(tr!("Sticker slots"))} currentCount={count} maxCount={max_stickers}
                        uploadButtonText={said(tr!("Upload sticker"))} onUploadClick={pick}
                        description={tr!("Sticker names need at least 2 characters and can use letters, numbers, and underscores. Images are resized to 320x320 pixels. Animations are not kept.")} />
                    <UploadDropZone onDrop={drop} description={said(tr!("Drag and drop a sticker file here (one at a time)"))} acceptMultiple={false} />
                </>
            })}
            {(status == FetchStatus::Pending).then(|| jsx! {
                <div className={styles::spinnerContainer} data-flx="guild.guild-tabs.guild-stickers-tab.spinner-container">
                    <Spinner data-flx="guild.guild-tabs.guild-stickers-tab.spinner" />
                </div>
            })}
            {(!query.is_empty() && is_empty).then(|| jsx! {
                <StatusSlate icon={MagnifyingGlassIcon::ICON} title={tr!("No stickers found")}
                    description={tr!("No stickers found matching your search.")} fullHeight />
            })}
            {(status == FetchStatus::Success && !is_empty).then(|| NEAR_VIEWPORT_SURFACE.provide(Some(resolve), jsx! {
                <div ref={grid} className={cx![styles::stickerGrid, density]} data-flx="guild.guild-tabs.guild-stickers-tab.sticker-grid">{items}</div>
            }))}
            {(status == FetchStatus::Error).then(|| jsx! {
                <StatusSlate icon={WarningCircleIcon::ICON} title={tr!("Failed to load stickers")}
                    description={tr!("There was an error loading the stickers. Try again.")}
                    actions={vec![StatusAction::new(texts::TRY_AGAIN, move || refresh.run())]} fullHeight />
            })}
        </div>
    }
}
