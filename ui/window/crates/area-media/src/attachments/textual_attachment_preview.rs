// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/embeds/attachments/TextualAttachmentPreview.tsx and TextualAttachmentPreviewModal.tsx

use super::csv_attachment_preview_utils::{get_csv_preview_layout, is_csv_attachment, parse_csv_preview, CsvPreview};
use super::textual_attachment_panels::{CsvAttachmentTablePanel, TextualAttachmentCodePanel};
use super::textual_attachment_preview_footer::{LanguageChoice, TextualAttachmentPreviewFooter, TextualPreviewContextMenu};
use super::textual_attachment_preview_utils::{
    fetch_textual_preview_text, get_initial_selected_language, get_line_count, infer_language_code, lines_of, remember_expanded,
    was_expanded, PreviewError, PreviewStatus, DEFAULT_PREVIEW_LINES, MAX_EXPANDED_PREVIEW_LINES,
};
use crate::messaging::attachment_preview_utils::{TEXT_PREVIEW_COLLAPSED_BYTES, TEXT_PREVIEW_MAX_BYTES};
use crate::messaging::file_download_utils::download;
use crate::messaging::media_viewer_item_utils::{proxy_url_of, url_of, MediaKind};
use base::constants::limit_constants::MAX_CODE_HIGHLIGHT_SOURCE_LENGTH;
use base::text::{utf16_len, utf16_truncate};
use base::tr;
use base::wire::Attachment;
use css::TextualAttachmentPreview as styles;
use markdown::highlight::use_highlighted_html;
use shared::messaging::use_near_viewport::{use_near_viewport, NearViewportOptions};
use state::messaging::textual_preview::textual_preview;
use std::cell::Cell;
use std::rc::Rc;
use ui::commands::context_menu_commands::open_from_event;
use ui::dialogs::modal;
use ui::utils::modal_utils::ModalSize;
use view::prelude::*;

/// As much of the text as is shown unfolded.
fn cut_to_expanded(text: &Str) -> Str {
    let lines = lines_of(text);
    let Some(left) = lines.len().checked_sub(MAX_EXPANDED_PREVIEW_LINES).filter(|left| *left > 0) else { return text.clone() };
    let mut shown = lines.into_iter().take(MAX_EXPANDED_PREVIEW_LINES).collect::<Vec<_>>();
    let label = tr!("{count, plural, one {... (# line left)} other {... (# lines left)}}", count = left);
    shown.push(&label);
    shown.join("\n").into()
}

/// `attachment` is one that `should_preview_attachment` said yes to.
#[component]
pub fn TextualAttachmentPreview(attachment: Attachment, spoiler_hidden: bool) -> Node {
    let id = attachment.id;
    let url = url_of(&attachment);
    let near = use_near_viewport(NearViewportOptions { remember_key: Some(url.clone()), ..Default::default() });
    let is_csv = is_csv_attachment(&attachment);
    let inferred = infer_language_code(&attachment);
    let selected_language = use_state(|| get_initial_selected_language(&inferred));
    let expanded = use_state(|| was_expanded(id));
    let fullscreen = use_state(|| false);
    let status = use_state(|| PreviewStatus::Loading);
    let text = use_state(|| None::<Str>);
    let known_id = use_ref(|| id);
    use_effect(id, with!((inferred) move || {
        if known_id.replace(id) != id {
            selected_language.set(get_initial_selected_language(&inferred));
            text.set(None);
            status.set(PreviewStatus::Loading);
            expanded.set(was_expanded(id));
            fullscreen.set(false);
        }
    }));
    let size = attachment.size;
    let should_fetch = near.is_near_viewport && !spoiler_hidden;
    use_effect((id, url.clone(), should_fetch), with!((url) move || {
        if !should_fetch {
            return None;
        }
        if url.is_empty() {
            status.set(PreviewStatus::Error(PreviewError::Network));
            return None;
        }
        if size > TEXT_PREVIEW_MAX_BYTES {
            status.set(PreviewStatus::Error(PreviewError::Size));
            return None;
        }
        status.set(PreviewStatus::Loading);
        let is_over = Rc::new(Cell::new(false));
        view::spawn(with!((is_over) async move {
            let fetched = fetch_textual_preview_text(&url).await;
            if is_over.get() {
                return;
            }
            match fetched {
                Ok(fetched) => {
                    text.set(Some(fetched.into()));
                    status.set(PreviewStatus::Loaded);
                }
                Err(error) => status.set(PreviewStatus::Error(error)),
            }
        }));
        Some(Cleanup::new(move || is_over.set(true)))
    }));

    let content = text.get();
    let is_expanded = expanded.get();
    let is_fullscreen = fullscreen.get();
    let now = status.get();
    let csv = use_memo((is_csv, content.clone()), || content.as_deref().filter(|_| is_csv).map(|text| Rc::new(parse_csv_preview(text))));
    let line_count = use_memo(content.clone(), || get_line_count(content.as_deref()));
    let item_count = if is_csv { csv.as_ref().map_or(0, |csv| csv.row_count) } else { line_count };
    let can_expand = item_count > DEFAULT_PREVIEW_LINES;
    let inline_text = use_memo((is_expanded, content.clone()), || {
        content.as_ref().map(|text| if is_expanded { cut_to_expanded(text) } else { text.clone() })
    });
    let visible_line_count = if now != PreviewStatus::Loaded || !is_expanded {
        DEFAULT_PREVIEW_LINES
    } else if is_csv {
        csv.as_ref().map_or(1, |csv| {
            let layout = get_csv_preview_layout(csv, MAX_EXPANDED_PREVIEW_LINES);
            layout.visible_row_count + usize::from(layout.hidden_row_count > 0)
        })
    } else {
        get_line_count(inline_text.as_deref())
    };
    use_effect((can_expand, is_expanded), move || {
        if !can_expand && is_expanded {
            expanded.set(false);
        }
    });
    use_effect((id, can_expand, is_expanded), move || remember_expanded(id, can_expand && is_expanded));

    let language = selected_language.get();
    let is_long = content.as_deref().is_some_and(|text| utf16_len(text) >= MAX_CODE_HIGHLIGHT_SOURCE_LENGTH as usize);
    let inline_source = use_memo((inline_text.clone(), is_expanded), || match &inline_text {
        Some(text) if !is_expanded => Str::from(utf16_truncate(text, TEXT_PREVIEW_COLLAPSED_BYTES).to_owned()),
        text => text.clone().unwrap_or_default(),
    });
    let highlighted = use_highlighted_html(Some(language.clone()).filter(|_| !is_long), inline_source);
    let fullscreen_source = content.clone().filter(|_| is_fullscreen).unwrap_or_default();
    let fullscreen_highlighted = use_highlighted_html(Some(language.clone()), fullscreen_source);

    let download_url = proxy_url_of(&attachment);
    let file_name = attachment.filename.clone();
    let on_download = Callback::new(move |()| {
        let name = if file_name.is_empty() { "file".into() } else { file_name.clone() };
        download(download_url.clone(), MediaKind::File, Some(name));
    });
    let on_more_options = Callback::new(move |event: MouseEvent| {
        event.prevent_default();
        event.stop_propagation();
        let on_download = on_download.clone();
        open_from_event(
            &event,
            move |_: Callback| jsx!(<TextualPreviewContextMenu onDownload={on_download.clone()} showWrapText={!is_csv} />),
            Default::default(),
        );
    });
    let language = LanguageChoice { inferred, selected: language, on_select: Callback::new(move |language| selected_language.set(language)) };
    let wrap_text = textual_preview().wrap_text();
    let is_open = is_expanded && can_expand;
    let toggle = can_expand.then(|| Callback::new(move |()| expanded.set(!is_expanded)));
    let panel = if is_csv {
        let max_rows = if is_expanded { MAX_EXPANDED_PREVIEW_LINES } else { DEFAULT_PREVIEW_LINES };
        jsx! {
            <CsvAttachmentTablePanel textContent={content.clone()} preview={csv.clone()} maxRows={max_rows} status={now.clone()}
                visibleLineCount={visible_line_count} isExpanded={is_expanded} isOpen={is_open} className={styles::inlinePreviewSurface} />
        }
    } else {
        jsx! {
            <TextualAttachmentCodePanel textContent={content.clone()} highlightedHtml={highlighted} status={now.clone()}
                visibleLineCount={visible_line_count} isOpen={is_open} wrapText={wrap_text} className={styles::inlinePreviewSurface} />
        }
    };
    jsx! {
        <>
            <div ref={near.node} className={styles::textualPreview} data-flx="channel.embeds.attachments.textual-attachment-preview.textual-preview">
                {panel}
                <TextualAttachmentPreviewFooter attachment={attachment.clone()} isCsv={is_csv} isExpanded={is_expanded} lineCount={item_count}
                    language={language.clone()} onMoreOptions={on_more_options.clone()}
                    onOpenFullscreen={Callback::new(move |()| fullscreen.set(true))} onToggleExpanded={toggle} />
            </div>
            {is_fullscreen.then(|| jsx! {
                <TextualAttachmentPreviewModal attachment={attachment} textContent={content} csv={csv} isCsv={is_csv}
                    highlightedHtml={fullscreen_highlighted} status={now} itemCount={item_count} language={language} wrapText={wrap_text}
                    onMoreOptions={on_more_options} onClose={Callback::new(move |()| fullscreen.set(false))} />
            })}
        </>
    }
}

#[component]
fn TextualAttachmentPreviewModal(
    attachment: Attachment,
    text_content: Option<Str>,
    csv: Option<Rc<CsvPreview>>,
    is_csv: bool,
    highlighted_html: Str,
    status: PreviewStatus,
    item_count: usize,
    language: LanguageChoice,
    wrap_text: bool,
    on_more_options: Callback<MouseEvent>,
    on_close: Callback,
) -> Node {
    let visible_line_count = item_count.max(1);
    let panel = if is_csv {
        jsx! {
            <CsvAttachmentTablePanel textContent={text_content} preview={csv} maxRows={usize::MAX} status={status}
                visibleLineCount={visible_line_count} isExpanded isOpen fillsAvailableSpace className={styles::modalPreviewSurface} />
        }
    } else {
        jsx! {
            <TextualAttachmentCodePanel textContent={text_content} highlightedHtml={highlighted_html} status={status}
                visibleLineCount={visible_line_count} isOpen fillsAvailableSpace wrapText={wrap_text} className={styles::modalPreviewSurface} />
        }
    };
    jsx! {
        <modal::Root size={ModalSize::Fullscreen} onClose={on_close} className={styles::modalRoot}
            data-flx="channel.embeds.attachments.textual-attachment-preview-modal.modal-root">
            <modal::ScreenReaderLabel text={tr!("Attachment preview")}
                data-flx="channel.embeds.attachments.textual-attachment-preview-modal.modal-screen-reader-label" />
            <div className={styles::modalLayout} data-flx="channel.embeds.attachments.textual-attachment-preview-modal.modal-layout">
                <div className={styles::modalBody} data-flx="channel.embeds.attachments.textual-attachment-preview-modal.modal-body">
                    {panel}
                </div>
                <TextualAttachmentPreviewFooter attachment={attachment} isCsv={is_csv} isExpanded={true} lineCount={item_count}
                    language={language} onMoreOptions={on_more_options} />
            </div>
        </modal::Root>
    }
}
