// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/emoji/components/{emojis/EmojiListItem,stickers/StickerGridItem}.tsx

use crate::confirm_modal::{ConfirmModal, Work};
use base::constants::guild_constants::guild_features;
use base::{tr, Id, Str};
use state::guilds;
use ui::commands::modal_commands::{self, modal};
use ui::checkbox::Checkbox;
use ui::ButtonVariant;
use view::prelude::*;

pub(super) struct Deletion {
    pub guild: Id,
    pub title: Str,
    pub description: Str,
    pub purge_label: Str,
    pub purge_flx: &'static str,
    /// Is told whether the files must go too; answers whether it worked.
    pub delete: Callback<bool, Work>,
}

/// Asks before an emoji or sticker is deleted; who may, can have its files removed as well.
pub(super) fn ask_to_delete(deletion: Deletion) {
    let Deletion { guild, title, description, purge_label, purge_flx, delete } = deletion;
    let guild = untracked(|| guilds().get_guild(guild));
    let can_purge = guild.is_some_and(|guild| guild.has_feature(guild_features::EXPRESSION_PURGE_ALLOWED));
    modal_commands::push(modal(move || {
        let checkbox = can_purge.then(|| {
            Callback::new(with!((purge_label) move |(checked, change): (bool, Callback<bool>)| jsx! {
                <Checkbox checked={checked} onChange={change} data-flx={purge_flx}>{purge_label.clone()}</Checkbox>
            }))
        });
        let delete = with!((delete) move |checked: bool| Some(delete.call(checked && can_purge)));
        jsx! {
            <ConfirmModal title={title.clone()} description={description.clone()} primaryText={tr!("Delete")}
                primaryVariant={ButtonVariant::Danger} checkbox={checkbox} onPrimary={delete} />
        }
    }));
}
