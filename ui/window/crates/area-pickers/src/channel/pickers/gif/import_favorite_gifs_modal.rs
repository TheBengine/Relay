// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/pickers/gif/ImportFavoriteGifsModal.tsx

use base::constants::limit_constants::MAX_FAVORITE_GIFS;
use base::tr;
use css::ImportFavoriteGifsModal as styles;
use state::{favorite_gif, favorite_gif_import};
use ui::commands::modal_commands;
use ui::components::form::Textarea;
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant};
use view::prelude::*;

const EXAMPLE_GIF_URLS: &str = "https://example.com/gif1.gif\nhttps://example.com/gif2.gif";

fn done() -> (Node, Node) {
    let import = favorite_gif_import();
    let (imported, skipped) = (import.imported_count(), import.skipped_count());
    let text = if skipped > 0 {
        tr!(
            "Import complete. Added {importedCount, plural, one {# GIF} other {# GIFs}}, skipped {skippedCount, number} (duplicates or over the limit).",
            importedCount = imported,
            skippedCount = skipped
        )
    } else {
        tr!("Import complete. Added {importedCount, plural, one {# GIF} other {# GIFs}}.", importedCount = imported)
    };
    let body = jsx! {
        <div className={styles::body} data-flx="channel.pickers.gif.import-favorite-gifs-modal.body">
            <p className={styles::description} data-flx="channel.pickers.gif.import-favorite-gifs-modal.description">{text}</p>
        </div>
    };
    let actions = jsx! {
        <>
            <Button onClick={move || favorite_gif_import().reset()} variant={ButtonVariant::Secondary}
                data-flx="channel.pickers.gif.import-favorite-gifs-modal.button.reset">{tr!("Import more")}</Button>
            <Button onClick={modal_commands::pop} variant={ButtonVariant::Primary}
                data-flx="channel.pickers.gif.import-favorite-gifs-modal.button.close">{tr!("Done")}</Button>
        </>
    };
    (body, actions)
}

fn running() -> (Node, Node) {
    let import = favorite_gif_import();
    let text = tr!(
        "Importing… {processedCount, number} / {totalCount, number} processed, {importedCount, number} added.",
        processedCount = import.processed_count(),
        totalCount = import.total_to_import(),
        importedCount = import.imported_count()
    );
    let width = format!("{}%", (import.progress() * 100.0).round());
    let body = jsx! {
        <div className={styles::body} data-flx="channel.pickers.gif.import-favorite-gifs-modal.body--2">
            <p className={styles::description} data-flx="channel.pickers.gif.import-favorite-gifs-modal.description--2">{text}</p>
            <div className={styles::progressTrack} data-flx="channel.pickers.gif.import-favorite-gifs-modal.progress-track">
                <div className={styles::progressBar} style={style! { "width" => width }}
                    data-flx="channel.pickers.gif.import-favorite-gifs-modal.progress-bar" />
            </div>
            <p className={styles::muted} data-flx="channel.pickers.gif.import-favorite-gifs-modal.muted">
                {tr!("You can close this modal. The import will continue in the background.")}
            </p>
        </div>
    };
    let actions = jsx! {
        <>
            <Button onClick={modal_commands::pop} variant={ButtonVariant::Secondary}
                data-flx="channel.pickers.gif.import-favorite-gifs-modal.button.close--2">{tr!("Close")}</Button>
            <Button onClick={move || favorite_gif_import().cancel_import()} variant={ButtonVariant::Danger}
                data-flx="channel.pickers.gif.import-favorite-gifs-modal.button.cancel">{tr!("Cancel import")}</Button>
        </>
    };
    (body, actions)
}

fn asking(text: State<Str>) -> (Node, Node) {
    let is_at_limit = favorite_gif().total_count() >= MAX_FAVORITE_GIFS as usize;
    let field = if is_at_limit {
        jsx! {
            <p className={styles::danger} data-flx="channel.pickers.gif.import-favorite-gifs-modal.danger">
                {tr!("You're at the favourite GIF limit.")}
            </p>
        }
    } else {
        jsx! {
            <Textarea label={tr!("GIF URLs")} value={text.get()} onChange={move |event: AnyEvent| text.set(event.value().into())}
                placeholder={EXAMPLE_GIF_URLS} minRows={8.0} maxRows={14.0} spellCheck="false" autoCapitalize="off"
                autoCorrect="off" autoComplete="off" data-flx="channel.pickers.gif.import-favorite-gifs-modal.textarea.set-text" />
        }
    };
    let body = jsx! {
        <div className={styles::body} data-flx="channel.pickers.gif.import-favorite-gifs-modal.body--3">
            <p className={styles::description} data-flx="channel.pickers.gif.import-favorite-gifs-modal.description--3">
                {tr!("Paste GIF URLs below, one per line.")}
            </p>
            {field}
        </div>
    };
    let import = move || {
        let text = untracked(|| text.get());
        view::spawn(async move { favorite_gif_import().start_import(&text).await });
    };
    let actions = jsx! {
        <>
            <Button onClick={modal_commands::pop} variant={ButtonVariant::Secondary}
                data-flx="channel.pickers.gif.import-favorite-gifs-modal.button.close--3">{tr!("Cancel")}</Button>
            <Button onClick={import} variant={ButtonVariant::Primary} disabled={text.get().trim().is_empty() || is_at_limit}
                data-flx="channel.pickers.gif.import-favorite-gifs-modal.button.import">{tr!("Import")}</Button>
        </>
    };
    (body, actions)
}

#[component]
pub fn ImportFavoriteGifsModal() -> Node {
    let text = use_state(Str::default);
    let is_done = favorite_gif_import().is_done();
    let was_done = use_ref(|| is_done);
    use_effect(is_done, move || {
        if was_done.replace(is_done) && !is_done {
            text.set(Str::default());
        }
    });
    let (body, actions) = if is_done {
        done()
    } else if favorite_gif_import().is_running() {
        running()
    } else {
        asking(text)
    };
    jsx! {
        <modal::Root size={ModalSize::Small} data-flx="channel.pickers.gif.import-favorite-gifs-modal.modal-root">
            <modal::Header title={tr!("Import favourite GIFs")} onClose={modal_commands::pop}
                data-flx="channel.pickers.gif.import-favorite-gifs-modal.modal-header" />
            <modal::Content data-flx="channel.pickers.gif.import-favorite-gifs-modal.modal-content">{body}</modal::Content>
            <modal::Footer data-flx="channel.pickers.gif.import-favorite-gifs-modal.modal-footer">{actions}</modal::Footer>
        </modal::Root>
    }
}
