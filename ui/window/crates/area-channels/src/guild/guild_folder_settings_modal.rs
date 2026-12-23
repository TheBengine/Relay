// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/modals/GuildFolderSettingsModal.tsx

use base::constants::user_constants::{guild_folder_flags, guild_folder_icons as folder_icons, DEFAULT_GUILD_FOLDER_ICON, UNCATEGORIZED_FOLDER_ID};
use base::wire::{self, Field};
use base::{time, tr};
use host::http::Error;
use icons::{BookmarkSimpleIcon, FolderIcon, GameControllerIcon, HeartIcon, Icon, MusicNoteIcon, ShieldIcon, StarIcon};
use state::user::user_settings::GuildFolder;
use state::user::user_settings_commands;
use state::{guilds, user_settings};
use ui::commands::modal_commands;
use ui::components::form::{extract_error_message, Input, Switch};
use ui::dialogs::{modal, ModalSize};
use ui::color_picker::ColorPickerField;
use ui::combobox::{Combobox, ComboboxOption};
use ui::{Button, ButtonVariant};
use ui_base::hooks::use_cursor_at_end;
use ui_base::theme::rem_from_px;
use view::prelude::*;

fn icon_node(name: &str) -> Node {
    let (icon, flx) = match name {
        folder_icons::STAR => (StarIcon::ICON, "guild.guild-folder-settings-modal.star-icon"),
        folder_icons::HEART => (HeartIcon::ICON, "guild.guild-folder-settings-modal.heart-icon"),
        folder_icons::BOOKMARK => (BookmarkSimpleIcon::ICON, "guild.guild-folder-settings-modal.bookmark-simple-icon"),
        folder_icons::GAME_CONTROLLER => (GameControllerIcon::ICON, "guild.guild-folder-settings-modal.game-controller-icon"),
        folder_icons::SHIELD => (ShieldIcon::ICON, "guild.guild-folder-settings-modal.shield-icon"),
        folder_icons::MUSIC_NOTE => (MusicNoteIcon::ICON, "guild.guild-folder-settings-modal.music-note-icon"),
        _ => (FolderIcon::ICON, "guild.guild-folder-settings-modal.folder-icon"),
    };
    jsx! { <Icon icon={icon} weight="fill" size={rem_from_px(18.0)} data-flx={flx} /> }
}

fn icon_options() -> Vec<ComboboxOption> {
    vec![
        ComboboxOption::new(folder_icons::FOLDER, tr!("Folder")),
        ComboboxOption::new(folder_icons::STAR, tr!("Star")),
        ComboboxOption::new(folder_icons::HEART, tr!("Heart")),
        ComboboxOption::new(folder_icons::BOOKMARK, tr!("Bookmark")),
        ComboboxOption::new(folder_icons::GAME_CONTROLLER, tr!("Game controller")),
        ComboboxOption::new(folder_icons::SHIELD, tr!("Shield")),
        ComboboxOption::new(folder_icons::MUSIC_NOTE, tr!("Music note")),
    ]
}

fn find_folder(id: i64) -> Option<GuildFolder> {
    rx::untracked(|| user_settings().guild_folders().iter().find(|folder| folder.id == Some(id)).cloned())
}

/// Every folder is sent; `change` is given the one meant.
async fn save_folder(id: i64, change: impl FnOnce(&mut GuildFolder)) -> Result<(), Error> {
    let mut folders = rx::untracked(|| user_settings().guild_folders()).to_vec();
    if let Some(folder) = folders.iter_mut().find(|folder| folder.id == Some(id)) {
        change(folder);
    }
    let sent = wire::UserSettings { guild_folders: Field::Is(folders.iter().map(Into::into).collect()), ..Default::default() };
    user_settings_commands::update(sent).await
}

/// The first three communities in it.
fn auto_generated_name(folder: &GuildFolder) -> Str {
    let names = folder.guild_ids.iter().take(3).filter_map(|id| guilds().get_guild(*id)).map(|guild| guild.name.to_string());
    time::list(names.collect(), "en-GB", r#"{"style":"narrow","type":"conjunction"}"#).into()
}

#[component]
fn GuildFolderSettingsModal(folder_id: i64) -> Node {
    let folder = use_memo(folder_id, move || find_folder(folder_id));
    let start = folder.clone();
    let edited = use_state(move || start);
    let is_saving = use_state(|| false);
    let is_deleting = use_state(|| false);
    let name_error = use_state(|| None::<Str>);
    let at_end = use_cursor_at_end();
    let (Some(folder), Some(shown)) = (folder, edited.get()) else { return Node::Empty };
    let change = move |change: &dyn Fn(&mut GuildFolder)| edited.update(|folder| folder.iter_mut().for_each(change));
    let save = with!((shown) move || {
        is_saving.set(true);
        name_error.set(None);
        let mut next = shown.clone();
        next.name = next.name.map(|name| Str::from(name.trim().to_owned())).filter(|name| !name.is_empty());
        next.color = next.color.filter(|color| *color != 0);
        view::spawn(async move {
            let saved = save_folder(folder_id, move |folder| *folder = next);
            match saved.await {
                Ok(()) => modal_commands::pop(),
                Err(error) => name_error.set(Some(extract_error_message(&error))),
            }
            is_saving.set(false);
        });
    });
    let delete = move || {
        is_deleting.set(true);
        view::spawn(async move {
            let deleted = save_folder(folder_id, |folder| {
                let guild_ids = std::mem::take(&mut folder.guild_ids);
                *folder = GuildFolder {
                    id: Some(UNCATEGORIZED_FOLDER_ID),
                    name: None,
                    color: None,
                    flags: 0,
                    icon: DEFAULT_GUILD_FOLDER_ICON.into(),
                    guild_ids,
                };
            });
            if deleted.await.is_ok() {
                modal_commands::pop();
            }
            is_deleting.set(false);
        });
    };
    let render_option = |(option, _): (ComboboxOption, bool)| jsx! {
        <span style={style! { "display" => "flex", "align-items" => "center", "gap" => rem_from_px(8.0) }}
            data-flx="guild.guild-folder-settings-modal.render-icon-option.span">
            {icon_node(option.value.as_deref().unwrap_or_default())}
            {option.label}
        </span>
    };
    let shows_icon = guild_folder_flags::SHOW_ICON_WHEN_COLLAPSED;
    jsx! {
        <modal::Root size={ModalSize::Small} centered data-flx="guild.guild-folder-settings-modal.modal-root">
            <modal::Header title={tr!("Folder settings")} data-flx="guild.guild-folder-settings-modal.modal-header" />
            <modal::Content data-flx="guild.guild-folder-settings-modal.modal-content">
                <modal::ContentLayout data-flx="guild.guild-folder-settings-modal.modal-content-layout">
                    <Input ref={at_end} autoFocus={true} label={tr!("Folder name")} placeholder={auto_generated_name(&folder)}
                        value={shown.name.clone().unwrap_or_default()}
                        onChange={move |event: InputEvent| {
                            let name = Str::from(event.value());
                            change(&|folder| folder.name = Some(name.clone()));
                            name_error.set(None);
                        }}
                        autoComplete="off" maxLength={100} error={name_error.get()}
                        data-flx="guild.guild-folder-settings-modal.input.name-change" />
                    <ColorPickerField label={tr!("Folder colour")} value={shown.color.unwrap_or(0)}
                        onChange={move |color: u32| change(&|folder| folder.color = Some(color))} />
                    <Switch label={tr!("Show icon when collapsed")} value={shown.flags & shows_icon == shows_icon}
                        onChange={move |shows: bool| change(&|folder| {
                            folder.flags = if shows { folder.flags | shows_icon } else { folder.flags & !shows_icon };
                        })}
                        data-flx="guild.guild-folder-settings-modal.switch.show-collapsed-icon-change" />
                    <Combobox label={tr!("Folder icon")} value={Some(shown.icon.clone())} options={icon_options()} isSearchable={false}
                        onChange={move |icon: Option<Str>| {
                            let Some(icon) = icon else { return };
                            change(&|folder| folder.icon = icon.clone());
                        }}
                        renderOption={render_option} data-flx="guild.guild-folder-settings-modal.select.icon-change" />
                </modal::ContentLayout>
            </modal::Content>
            <modal::Footer data-flx="guild.guild-folder-settings-modal.modal-footer">
                <Button onClick={delete} submitting={is_deleting.get()} variant={ButtonVariant::Danger}
                    data-flx="guild.guild-folder-settings-modal.button.delete">{tr!("Delete folder")}</Button>
                <Button onClick={modal_commands::pop} variant={ButtonVariant::Secondary}
                    data-flx="guild.guild-folder-settings-modal.button.cancel">{tr!("Cancel")}</Button>
                <Button onClick={save} submitting={is_saving.get()} data-flx="guild.guild-folder-settings-modal.button.save">{tr!("Save")}</Button>
            </modal::Footer>
        </modal::Root>
    }
}

pub fn open(folder_id: i64) {
    modal_commands::push(move || jsx! { <GuildFolderSettingsModal folder_id={folder_id} /> });
}
