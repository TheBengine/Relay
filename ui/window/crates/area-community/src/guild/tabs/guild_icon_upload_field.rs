// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/modals/guild_tabs/guild_overview_tab/fields/GuildIconUploadField.tsx

use crate::said;
use base::tr;
use css::GuildOverviewTab as styles;
use shared::guild_icon::GuildIcon;
use state::slots::{ChooseImage, CHOOSE_IMAGE};
use state::Guild;
use std::rc::Rc;
use ui::{Button, ButtonVariant};
use view::prelude::*;

/// `icon`: `None` as it is, `Some(None)` taken away, else a new one as a data address.
#[component]
pub fn GuildIconUploadField(
    guild: Rc<Guild>,
    name: Str,
    icon: Option<Option<Str>>,
    on_change: Callback<Option<Str>>,
    can_manage_guild: bool,
    error: Option<Str>,
) -> Node {
    let animated = guild.has_feature("ANIMATED_ICON");
    let pick = with!((on_change) move || CHOOSE_IMAGE.call(ChooseImage {
        policy: "guild_icon",
        crop: "guild_icon",
        title: tr!("Change icon"),
        animated,
        on_done: Callback::new(with!((on_change) move |url: Str| on_change.call(Some(url)))),
    }));
    let is_cleared = matches!(icon, Some(None));
    let preview = icon.clone().flatten();
    let show_remove = (guild.icon.is_some() || preview.is_some()) && !is_cleared;
    let picture = match &preview {
        Some(url) => jsx! {
            <div className={styles::iconPreview} style={style! { "background-image" => format!("url({url})") }}
                data-flx="guild.guild-tabs.guild-overview-tab.fields.guild-icon-upload-field.icon-preview" />
        },
        None => jsx! {
            <div className={styles::iconPreview} data-flx="guild.guild-tabs.guild-overview-tab.fields.guild-icon-upload-field.icon-preview--2">
                <GuildIcon id={guild.id} name={name} icon={guild.icon.clone().filter(|_| !is_cleared)} sizePx={80.0} />
            </div>
        },
    };
    jsx! {
        <div data-flx="guild.guild-tabs.guild-overview-tab.fields.guild-icon-upload-field.div">
            <div className={styles::iconField} data-flx="guild.guild-tabs.guild-overview-tab.fields.guild-icon-upload-field.icon-field">
                {said(tr!("Icon"))}
            </div>
            <div className={styles::iconUploadContainer}
                data-flx="guild.guild-tabs.guild-overview-tab.fields.guild-icon-upload-field.icon-upload-container">
                {picture}
                <div className={styles::iconUploadActions}
                    data-flx="guild.guild-tabs.guild-overview-tab.fields.guild-icon-upload-field.icon-upload-actions">
                    <div className={styles::iconUploadButtons}
                        data-flx="guild.guild-tabs.guild-overview-tab.fields.guild-icon-upload-field.icon-upload-buttons">
                        <Button variant={ButtonVariant::Primary} small onClick={pick} disabled={!can_manage_guild}
                            data-flx="guild.guild-tabs.guild-overview-tab.fields.guild-icon-upload-field.button.pick-file">
                            {said(tr!("Upload icon"))}
                        </Button>
                        {show_remove.then(|| jsx! {
                            <Button variant={ButtonVariant::Secondary} small onClick={move || on_change.call(None)} disabled={!can_manage_guild}
                                data-flx="guild.guild-tabs.guild-overview-tab.fields.guild-icon-upload-field.button.clear">
                                {said(tr!("Remove"))}
                            </Button>
                        })}
                    </div>
                </div>
            </div>
            {error.map(|error| jsx! {
                <p className={styles::errorMessage} data-flx="guild.guild-tabs.guild-overview-tab.fields.guild-icon-upload-field.error-message">
                    {error}
                </p>
            })}
        </div>
    }
}
