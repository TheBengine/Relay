// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/modals/GuildFolderSettingsModal.tsx

use base::constants::user_constants::{
    guild_folder_flags::SHOW_ICON_WHEN_COLLAPSED, guild_folder_icons, DEFAULT_GUILD_FOLDER_ICON, UNCATEGORIZED_FOLDER_ID,
};
use base::{texts, tr, wire};
use icons::{BookmarkSimpleIcon, FolderIcon, GameControllerIcon, HeartIcon, MusicNoteIcon, ShieldIcon, StarIcon, Weight};
use state::user::locale_utils::get_formatting_locale;
use state::user::user_settings::GuildFolder;
use state::user::user_settings_commands;
use state::{guilds, user_settings};
use ui::color_picker::ColorPickerField;
use ui::combobox::{Combobox, ComboboxOption};
use ui::commands::modal_commands;
use ui::components::form::{extract_error_message, Input, Switch};
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant};
use ui_base::hooks::use_cursor_at_end;
use ui_base::theme::rem_from_px;
use view::prelude::*;

fn icon_options() -> Vec<ComboboxOption> {
    use guild_folder_icons::*;
    vec![
        ComboboxOption::new(FOLDER, tr!("Folder")),
        ComboboxOption::new(STAR, tr!("Star")),
        ComboboxOption::new(HEART, tr!("Heart")),
        ComboboxOption::new(BOOKMARK, tr!("Bookmark")),
        ComboboxOption::new(GAME_CONTROLLER, tr!("Game controller")),
        ComboboxOption::new(SHIELD, tr!("Shield")),
        ComboboxOption::new(MUSIC_NOTE, tr!("Music note")),
    ]
}

fn icon_of(icon: &str) -> Node {
    use guild_folder_icons::*;
    let (weight, size) = (Weight::Fill, rem_from_px(18.0));
    match icon {
        FOLDER => jsx!(<FolderIcon weight={weight} size={size} data-flx="guild.guild-folder-settings-modal.folder-icon" />),
        STAR => jsx!(<StarIcon weight={weight} size={size} data-flx="guild.guild-folder-settings-modal.star-icon" />),
        HEART => jsx!(<HeartIcon weight={weight} size={size} data-flx="guild.guild-folder-settings-modal.heart-icon" />),
        BOOKMARK => jsx!(<BookmarkSimpleIcon weight={weight} size={size} data-flx="guild.guild-folder-settings-modal.bookmark-simple-icon" />),
        GAME_CONTROLLER => jsx!(<GameControllerIcon weight={weight} size={size} data-flx="guild.guild-folder-settings-modal.game-controller-icon" />),
        SHIELD => jsx!(<ShieldIcon weight={weight} size={size} data-flx="guild.guild-folder-settings-modal.shield-icon" />),
        MUSIC_NOTE => jsx!(<MusicNoteIcon weight={weight} size={size} data-flx="guild.guild-folder-settings-modal.music-note-icon" />),
        _ => Node::Empty,
    }
}

fn render_icon_option((option, _): (ComboboxOption, bool)) -> Node {
    jsx! {
        <span style={style! { "display" => "flex", "align-items" => "center", "gap" => rem_from_px(8.0) }}
            data-flx="guild.guild-folder-settings-modal.render-icon-option.span">
            {icon_of(option.value.as_deref().unwrap_or_default())}
            {option.label}
        </span>
    }
}

/// All folders, with this one changed.
fn with_folder(id: i64, change: impl Fn(&GuildFolder) -> GuildFolder) -> wire::UserSettings {
    let folders = rx::untracked(|| user_settings().guild_folders());
    let changed = |folder: &GuildFolder| if folder.id == Some(id) { (&change(folder)).into() } else { folder.into() };
    wire::UserSettings { guild_folders: wire::Field::Is(folders.iter().map(changed).collect()), ..Default::default() }
}

/// The names of its first three communities.
fn auto_generated_name(folder: &GuildFolder) -> String {
    let names = folder.guild_ids.iter().take(3).filter_map(|id| guilds().get_guild(*id)).map(|guild| guild.name.to_string()).collect();
    base::time::list(names, &get_formatting_locale(), r#"{"style":"narrow","type":"conjunction"}"#)
}

#[component]
fn GuildFolderSettingsModal(folder_id: i64) -> Node {
    let folder = use_memo(folder_id, || {
        rx::untracked(|| user_settings().guild_folders()).iter().find(|folder| folder.id == Some(folder_id)).cloned()
    });
    let first = |of: fn(&GuildFolder) -> u32| folder.as_ref().map_or(0, of);
    let name = use_state(|| folder.as_ref().and_then(|folder| folder.name.clone()).unwrap_or_default());
    let color = use_state(|| first(|folder| folder.color.unwrap_or(0)));
    let flags = use_state(|| first(|folder| folder.flags));
    let icon = use_state(|| folder.as_ref().map_or(DEFAULT_GUILD_FOLDER_ICON.into(), |folder| folder.icon.clone()));
    let is_saving = use_state(|| false);
    let is_deleting = use_state(|| false);
    let name_error = use_state(|| None::<Str>);
    let name_ref = use_cursor_at_end();
    let Some(folder) = &folder else { return Node::Empty };

    let save = move || {
        is_saving.set(true);
        name_error.set(None);
        let trimmed = Str::from(name.get().trim().to_string());
        let update = user_settings_commands::update(with_folder(folder_id, |folder| GuildFolder {
            name: Some(trimmed.clone()).filter(|name| !name.is_empty()),
            color: Some(color.get()).filter(|color| *color != 0),
            flags: flags.get(),
            icon: icon.get(),
            ..folder.clone()
        }));
        view::spawn(async move {
            match update.await {
                Ok(()) => modal_commands::pop(),
                Err(error) => name_error.set(Some(extract_error_message(&error))),
            }
            is_saving.set(false);
        });
    };
    let delete = move || {
        is_deleting.set(true);
        let update = user_settings_commands::update(with_folder(folder_id, |folder| GuildFolder {
            id: Some(UNCATEGORIZED_FOLDER_ID),
            name: None,
            color: None,
            flags: 0,
            icon: DEFAULT_GUILD_FOLDER_ICON.into(),
            guild_ids: folder.guild_ids.clone(),
        }));
        view::spawn(async move {
            if update.await.is_ok() {
                modal_commands::pop();
            }
            is_deleting.set(false);
        });
    };
    let change_name = move |event: AnyEvent| {
        name.set(event.value().into());
        name_error.set(None);
    };
    let change_flag = move |on: bool| {
        flags.set(if on { flags.get() | SHOW_ICON_WHEN_COLLAPSED } else { flags.get() & !SHOW_ICON_WHEN_COLLAPSED });
    };
    jsx! {
        <modal::Root size={ModalSize::Small} centered data-flx="guild.guild-folder-settings-modal.modal-root">
            <modal::Header title={texts::FOLDER_SETTINGS} data-flx="guild.guild-folder-settings-modal.modal-header" />
            <modal::Content data-flx="guild.guild-folder-settings-modal.modal-content">
                <modal::ContentLayout data-flx="guild.guild-folder-settings-modal.modal-content-layout">
                    <Input ref={name_ref} autoFocus={true} label={tr!("Folder name")} placeholder={auto_generated_name(folder)} value={name.get()}
                        onChange={change_name} autoComplete="off" maxLength={100} error={name_error.get()}
                        data-flx="guild.guild-folder-settings-modal.input.name-change" />
                    <ColorPickerField label={tr!("Folder colour")} value={color.get()} onChange={move |value| color.set(value)} />
                    <Switch label={tr!("Show icon when collapsed")} value={flags.get() & SHOW_ICON_WHEN_COLLAPSED != 0} onChange={change_flag}
                        data-flx="guild.guild-folder-settings-modal.switch.show-collapsed-icon-change" />
                    <Combobox label={tr!("Folder icon")} value={Some(icon.get())} options={icon_options()}
                        onChange={move |value: Option<Str>| if let Some(value) = value { icon.set(value) }} isSearchable={false}
                        renderOption={Callback::new(render_icon_option)} data-flx="guild.guild-folder-settings-modal.select.icon-change" />
                </modal::ContentLayout>
            </modal::Content>
            <modal::Footer data-flx="guild.guild-folder-settings-modal.modal-footer">
                <Button onClick={delete} submitting={is_deleting.get()} variant={ButtonVariant::Danger}
                    data-flx="guild.guild-folder-settings-modal.button.delete">
                    {tr!("Delete folder")}
                </Button>
                <Button onClick={modal_commands::pop} variant={ButtonVariant::Secondary} data-flx="guild.guild-folder-settings-modal.button.cancel">
                    {texts::CANCEL}
                </Button>
                <Button onClick={save} submitting={is_saving.get()} data-flx="guild.guild-folder-settings-modal.button.save">{texts::SAVE}</Button>
            </modal::Footer>
        </modal::Root>
    }
}

pub fn open(folder_id: i64) {
    modal_commands::push(modal_commands::modal(move || jsx! { <GuildFolderSettingsModal folderId={folder_id} /> }));
}
