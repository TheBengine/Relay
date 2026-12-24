// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/modals/guild_tabs/guild_overview_tab/{index,sections/BrandingSection,
// components/GuildOverviewTabSettingsSection}.tsx and guild/utils/guild_tabs/GuildOverviewTabUtils.tsx

//! Name, picture and handing the community to someone else. Banner, invite pictures, idle channel, join messages, visits, the default for
//! notifications, channel names and the owner's crown are not offered in Relay.

use super::guild_icon_upload_field::GuildIconUploadField;
use super::owner_transfer_section::OwnerTransferSection;
use crate::said;
use base::wire::Field;
use base::{tr, Id, Permissions};
use css::GuildOverviewTab as styles;
use state::guild::guild_commands::{self, GuildUpdatePayload};
use state::{guilds, permission, slots};
use ui::commands::toast_commands;
use ui::components::form::{extract_error_message, Form, Input};
use ui::state::unsaved_changes::{unsaved_changes, TabData};
use view::prelude::*;

const TAB: &str = "overview";

#[component]
pub fn SettingsSection(title: Node, description: Option<Node>, children: Node) -> Node {
    jsx! {
        <section className={styles::section} data-flx="guild.guild-tabs.guild-overview-tab.settings-section.section">
            <div className={styles::sectionHeader} data-flx="guild.guild-tabs.guild-overview-tab.settings-section.section-header">
                <h2 className={styles::sectionTitle} data-flx="guild.guild-tabs.guild-overview-tab.settings-section.section-title">{title}</h2>
                {description.map(|description| jsx! {
                    <div className={styles::sectionDescription} data-flx="guild.guild-tabs.guild-overview-tab.settings-section.section-description">
                        {description}
                    </div>
                })}
            </div>
            {children}
        </section>
    }
}

#[component]
pub fn GuildOverviewTab(guild_id: Id) -> Node {
    let guild = guilds().get_guild(guild_id);
    // Only what was changed here, so that news from others shows up in the rest.
    let name = use_state(|| None::<Str>);
    let icon = use_state(|| None::<Option<Str>>);
    let is_submitting = use_state(|| false);
    let error = use_state(|| None::<Str>);
    let saved_name = guild.as_ref().map(|guild| guild.name.clone()).unwrap_or_default();
    let name_change = name.get().filter(|name| *name != saved_name);
    let has_changes = name_change.is_some() || icon.with(Option::is_some);
    let reset = Callback::new(move |()| {
        name.set(None);
        icon.set(None);
        error.set(None);
    });
    let save = Callback::new(with!((name_change) move |()| {
        let mut update = GuildUpdatePayload::default();
        if let Some(name) = name_change.clone() {
            update.name = Field::Is(name);
        }
        if let Some(icon) = icon.get() {
            update.icon = icon.map_or(Field::Null, Field::Is);
        }
        if update == GuildUpdatePayload::default() || is_submitting.get() {
            return;
        }
        is_submitting.set(true);
        error.set(None);
        view::spawn(async move {
            match guild_commands::update(guild_id, &update).await {
                Ok(_) => {
                    name.set(None);
                    icon.set(None);
                    toast_commands::brief_success(tr!("Community updated"));
                }
                Err(problem) => error.set(Some(extract_error_message(&problem))),
            }
            is_submitting.set(false);
        });
    }));
    use_effect(has_changes, move || unsaved_changes().set_unsaved_changes(TAB, has_changes));
    use_effect((name.get(), icon.get(), is_submitting.get(), saved_name.clone()), with!((save) move || {
        unsaved_changes().set_tab_data(TAB, TabData {
            on_reset: Some(reset),
            on_save: Some(save),
            is_submitting: is_submitting.get(),
            ..Default::default()
        });
    }));
    use_effect((), || || unsaved_changes().clear_unsaved_changes(TAB));
    let Some(guild) = guild else { return Node::Empty };
    let can_manage_guild = permission().can(Permissions::MANAGE_GUILD, &guild);
    let shown_name = name.get().unwrap_or(saved_name);
    jsx! {
        <div className={styles::container} data-flx="guild.guild-tabs.guild-overview-tab.container">
            {slots::RELAY_KIND_NOTICE.call((guild_id, "margin-bottom", 24))}
            <Form onSubmit={save} data-flx="guild.guild-tabs.guild-overview-tab.form.save">
                <SettingsSection title={said(tr!("Branding"))}>
                    <div className={styles::brandingContent} data-flx="guild.guild-tabs.guild-overview-tab.branding-section.branding-content">
                        <GuildIconUploadField guild={guild} name={&shown_name} icon={icon.get()} onChange={move |url: Option<Str>| icon.set(Some(url))}
                            canManageGuild={can_manage_guild} error={None::<Str>} />
                        <Input data-flx="guild.guild-tabs.guild-overview-tab.branding-section.input.text" name="name" type="text" label={tr!("Name")}
                            placeholder={tr!("My awesome community")} minLength={1} maxLength={100} error={error.get()} disabled={!can_manage_guild}
                            value={shown_name} onChange={move |event: AnyEvent| name.set(Some(event.value().into()))} />
                    </div>
                </SettingsSection>
                <OwnerTransferSection guildId={guild_id} />
            </Form>
        </div>
    }
}
