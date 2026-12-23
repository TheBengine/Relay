// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/components/modals/AssetSourceModal.tsx

use base::tr;
use css::AssetSourceModal as styles;
use icons::{GifIcon, UploadSimpleIcon, Weight};
use state::slots::{GifPick, GIF_PICKER};
use state::runtime_config;
use std::future::Future;
use std::pin::Pin;
use ui::commands::modal_commands::{self, modal as window};
use ui::dialogs::{modal, ModalSize};
use ui_base::focus_ring::FocusRing;
use ui_base::theme::rem_from_px;
use view::prelude::*;
use web::File;

/// `on_pick_upload` asks for a file and deals with it; this window closes when that is over.
#[derive(Clone, PartialEq)]
pub struct AssetSource {
    pub title: Str,
    pub upload_hint: Str,
    pub on_pick_upload: Callback<(), Pin<Box<dyn Future<Output = ()>>>>,
    /// The GIF as a file; without it only files are offered.
    pub on_select_gif: Option<Callback<File>>,
}

#[component]
fn AssetSourceModal(source: AssetSource) -> Node {
    let AssetSource { title, upload_hint, on_pick_upload, on_select_gif } = source;
    let pick_upload = move || {
        let key = modal_commands::top_modal_key();
        let work = on_pick_upload.call(());
        view::spawn(async move {
            work.await;
            if let Some(key) = key {
                modal_commands::pop_with_key(&key);
            }
        });
    };
    let gif_card = on_select_gif.map(|on_select| {
        let pick_gif = move || {
            modal_commands::pop();
            GIF_PICKER.call(GifPick { title: tr!("Choose a GIF"), on_select: on_select.clone() });
        };
        jsx! {
            <FocusRing offset={-2.0} data-flx="expressions.asset-source-modal.focus-ring--2">
                <button type="button" className={styles::card} onClick={pick_gif} data-flx="expressions.asset-source-modal.card.pick-gif">
                    <div className={styles::cardIcon} data-flx="expressions.asset-source-modal.card-icon--2">
                        <GifIcon size={rem_from_px(24.0)} weight={Weight::Bold} data-flx="expressions.asset-source-modal.gif-icon" />
                    </div>
                    <div className={styles::cardLabel} data-flx="expressions.asset-source-modal.card-label--2">
                        {runtime_config().gif_provider_display_name()}
                    </div>
                    <div className={styles::cardHint} data-flx="expressions.asset-source-modal.card-hint--2">
                        {tr!("Search GIFs and pick your favourite")}
                    </div>
                </button>
            </FocusRing>
        }
    });
    let cards = format!("{} {}", styles::cards, if gif_card.is_some() { "" } else { styles::cardsSingle });
    jsx! {
        <modal::Root size={ModalSize::Small} data-flx="expressions.asset-source-modal.modal-root">
            <modal::Header title={title} onClose={modal_commands::pop} data-flx="expressions.asset-source-modal.modal-header" />
            <modal::Content data-flx="expressions.asset-source-modal.modal-content">
                <div className={cards} data-flx="expressions.asset-source-modal.cards">
                    <FocusRing offset={-2.0} data-flx="expressions.asset-source-modal.focus-ring">
                        <button type="button" className={styles::card} onClick={pick_upload}
                            data-flx="expressions.asset-source-modal.card.pick-upload">
                            <div className={styles::cardIcon} data-flx="expressions.asset-source-modal.card-icon">
                                <UploadSimpleIcon size={rem_from_px(24.0)} weight={Weight::Bold} data-flx="expressions.asset-source-modal.upload-icon" />
                            </div>
                            <div className={styles::cardLabel} data-flx="expressions.asset-source-modal.card-label">{tr!("Upload a file")}</div>
                            <div className={styles::cardHint} data-flx="expressions.asset-source-modal.card-hint">{upload_hint}</div>
                        </button>
                    </FocusRing>
                    {gif_card}
                </div>
            </modal::Content>
        </modal::Root>
    }
}

pub fn open_asset_source_modal(source: AssetSource) {
    modal_commands::push(window(move || jsx! { <AssetSourceModal source={&source} /> }));
}
