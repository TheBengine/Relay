// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/pickers/memes/DeleteMemeConfirmation.tsx

use base::tr;
use shared::confirm_modal::{ConfirmModal, Work};
use state::expressions::favorite_meme::FavoriteMeme;
use state::expressions::favorite_meme_commands::delete_favorite_meme;
use std::rc::Rc;
use ui::commands::modal_commands::{self, modal};
use ui::ButtonVariant;
use view::prelude::*;

pub fn open_delete_meme_confirmation(meme: Rc<FavoriteMeme>) {
    modal_commands::push(modal(move || {
        let id = meme.id;
        let delete = move |_: bool| {
            view::spawn(async move { drop(delete_favorite_meme(id).await) });
            None::<Work>
        };
        jsx! {
            <ConfirmModal title={tr!("Delete saved media")}
                description={tr!("Delete \"{memeName}\"? Can't be undone.", memeName = meme.name.clone())}
                primaryText={tr!("Delete")} primaryVariant={ButtonVariant::Danger} onPrimary={delete} />
        }
    }));
}
