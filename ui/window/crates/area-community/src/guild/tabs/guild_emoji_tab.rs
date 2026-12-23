// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/modals/guild_tabs/GuildEmojiTab.tsx

use super::guild_expressions::{use_expressions, FetchStatus};
use crate::expressions::emoji_upload::upload_emojis;
use crate::expressions::upload_area::{UploadDropZone, UploadSlotInfo};
use crate::said;
use base::rules::assets::Asset;
use base::wire::Emoji;
use base::{tr, Id};
use css::GuildEmojiTab as styles;
use icons::{MagnifyingGlassIcon, WarningCircleIcon, Weight};
use shared::expressions::emoji_list_item::{EmojiListHeader, EmojiListItem};
use shared::expressions::file_picker::open_file_picker;
use shared::match_sorter::match_sorter;
use state::guilds;
use std::rc::Rc;
use ui::components::form::Input;
use ui::components::spinner::Spinner;
use ui_base::theme::rem_from_px;
use view::prelude::*;
use web::File;

#[component]
pub fn GuildEmojiTab(guild_id: Id) -> Node {
    let emojis = use_expressions::<Emoji>(guild_id);
    let search_query = use_state(Str::default);
    let Some(guild) = guilds().get_guild(guild_id) else { return Node::Empty };
    let (max_emojis, max_size) = (guild.max_emojis(), guild.max_emoji_size());
    let upload = with!((emojis) move |files: Vec<File>| {
        let (fetch, count) = (emojis.fetch.clone(), emojis.list.with(Vec::len));
        view::spawn(async move {
            upload_emojis(guild_id, files, max_emojis - count as f64, max_size, async move || fetch.call(()).await).await;
        });
    });
    let upload = Callback::new(upload);
    let pick = with!((upload) move || {
        let upload = upload.clone();
        view::spawn(async move {
            let files = open_file_picker(&Asset::Emoji.accept(true), true).await;
            if !files.is_empty() {
                upload.call(files);
            }
        });
    });
    let list = emojis.list;
    let rename = Callback::new(move |(id, name): (Id, Str)| {
        list.update(|list| list.iter_mut().filter(|emoji| emoji.id == id).for_each(|emoji| emoji.name = name.clone()));
    });
    let remove = Callback::new(move |id: Id| list.update(|list| list.retain(|emoji| emoji.id != id)));
    let query = search_query.get();
    let all = list.get();
    let count = all.len();
    let found = if query.is_empty() { all } else { match_sorter(all, &query, |emoji| vec![emoji.name.clone()]) };
    let nothing_found = !query.is_empty() && found.is_empty();
    let has_found = !found.is_empty();
    let (animated, still): (Vec<Emoji>, Vec<Emoji>) = found.into_iter().partition(|emoji| emoji.animated);
    // `number`: what the names of the second section end in.
    let section = |shown: Vec<Emoji>, title: Str, number: &str| {
        let flx = |part: &str| format!("guild.guild-tabs.guild-emoji-tab.{part}{number}");
        let items: Vec<Node> = shown.into_iter().map(|emoji| {
            let (id, can_modify) = (emoji.id, emojis.can_modify(emoji.user.value()));
            jsx! { <EmojiListItem key={id} guildId={guild_id} emoji={Rc::new(emoji)} canModify={can_modify} onRename={rename.clone()} onRemove={remove.clone()} /> }
        }).collect();
        (!items.is_empty()).then(|| jsx! {
            <div className={styles::emojiSection} data-flx={flx("emoji-section")}>
                <h3 className={styles::emojiSectionTitle} data-flx={flx("emoji-section-title")}>{title}</h3>
                <EmojiListHeader />
                <div className={styles::emojiItemsList} data-flx={flx("emoji-items-list")}>{items}</div>
            </div>
        })
    };
    let status = emojis.status.get();
    jsx! {
        <div className={styles::container} data-flx="guild.guild-tabs.guild-emoji-tab.container">
            <div className={styles::controls} data-flx="guild.guild-tabs.guild-emoji-tab.controls">
                <Input type="text" placeholder={tr!("Search emojis")} value={&query} onChange={move |event: AnyEvent| search_query.set(event.value().into())}
                    leftIcon={jsx! { <MagnifyingGlassIcon size={rem_from_px(16.0)} weight={Weight::Bold} data-flx="guild.guild-tabs.guild-emoji-tab.magnifying-glass-icon" /> }}
                    className={styles::searchInput} data-flx="guild.guild-tabs.guild-emoji-tab.search-input.set-search-query.text" />
            </div>
            {(status == FetchStatus::Error).then(|| jsx! {
                <div className={styles::notice} data-flx="guild.guild-tabs.guild-emoji-tab.notice">
                    <p className={styles::noticeText} data-flx="guild.guild-tabs.guild-emoji-tab.notice-text">
                        <WarningCircleIcon size={rem_from_px(32.0)} weight={Weight::Fill} data-flx="guild.guild-tabs.guild-emoji-tab.warning-circle-icon" />
                        {said(tr!("Failed to load emojis. Try again later."))}
                    </p>
                </div>
            })}
            {emojis.can_create.then(|| jsx! {
                <>
                    <UploadSlotInfo title={said(tr!("Emoji slots"))} currentCount={count} maxCount={max_emojis}
                        uploadButtonText={said(tr!("Upload emoji"))} onUploadClick={pick}
                        description={tr!("Emoji names need at least 2 characters and can use letters, numbers, and underscores. Images are resized to 128x128 pixels. Animations are not kept.")} />
                    <UploadDropZone onDrop={upload} description={said(tr!("Drag and drop emoji files here"))} />
                </>
            })}
            {nothing_found.then(|| jsx! {
                <div className={styles::notice} data-flx="guild.guild-tabs.guild-emoji-tab.notice--2">
                    <p className={styles::noticeText} data-flx="guild.guild-tabs.guild-emoji-tab.notice-text--2">
                        {said(tr!("No emojis found matching your search."))}
                    </p>
                </div>
            })}
            {(status == FetchStatus::Pending).then(|| jsx! {
                <div className={styles::spinnerContainer} data-flx="guild.guild-tabs.guild-emoji-tab.spinner-container">
                    <Spinner data-flx="guild.guild-tabs.guild-emoji-tab.spinner" />
                </div>
            })}
            {(status == FetchStatus::Success && has_found).then(|| {
                let (stills, moving) = (still.len(), animated.len());
                jsx! {
                    <div className={styles::emojiSections} data-flx="guild.guild-tabs.guild-emoji-tab.emoji-sections">
                        {section(still, tr!("Non-animated emoji ({emojiCount})", emojiCount = stills), "")}
                        {section(animated, tr!("Animated emoji ({emojiCount})", emojiCount = moving), "--2")}
                    </div>
                }
            })}
        </div>
    }
}
