// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/pickers/gif/GifPicker.tsx
// and fluxer_app/src/features/expressions/components/modals/GifPickerSelectModal.tsx

use super::gif_file_download::download_gif_as_image_file;
use super::gif_picker_view::GifPickerView;
use crate::channel::pickers::shared::gif_video_pool::GifVideoPoolProvider;
use css::GifPickerSelectModal as styles;
use state::expressions::gif_commands::Gif;
use state::slots::GifPick;
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::dialogs::{modal, ModalSize};
use view::js_sys::Array;
use view::prelude::*;

/// `select_gif`: a GIF is chosen for something else than a message.
#[component]
pub fn GifPicker(on_close: Option<Callback>, select_gif: Option<Callback<Rc<Gif>>>) -> Node {
    jsx! { <GifVideoPoolProvider><GifPickerView onClose={on_close} selectGif={select_gif} /></GifVideoPoolProvider> }
}

#[component]
fn GifPickerSelectModal(title: Str, on_select: Callback<Rc<Gif>>) -> Node {
    jsx! {
        <modal::Root size={ModalSize::Small} className={styles::root} data-flx="expressions.gif-picker-select-modal.modal-root">
            <modal::Header title={title} onClose={modal_commands::pop} data-flx="expressions.gif-picker-select-modal.modal-header" />
            <div className={styles::pickerBody} data-flx="expressions.gif-picker-select-modal.picker-body">
                <GifPicker selectGif={on_select} onClose={modal_commands::pop} />
            </div>
        </modal::Root>
    }
}

/// Gives the chosen GIF as a file; an empty one when it cannot be fetched, which is refused like any broken picture.
pub fn open_gif_picker_select_modal(pick: GifPick) {
    let GifPick { title, on_select } = pick;
    let select = Callback::new(move |gif: Rc<Gif>| {
        let on_select = on_select.clone();
        view::spawn(async move {
            let file = download_gif_as_image_file(&gif).await;
            if let Some(file) = file.or_else(|| web::File::new_with_str_sequence(&Array::new(), "gif.gif").ok()) {
                on_select.call(file);
            }
        });
    });
    modal_commands::push(modal_commands::modal(move || {
        jsx! {
            <GifPickerSelectModal title={title.clone()} onSelect={select.clone()} />
        }
    }));
}
