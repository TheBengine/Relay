// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/embeds/attachments/TextualAttachmentCodePanel.tsx and CsvAttachmentTablePanel.tsx

use super::csv_attachment_preview_utils::{build_csv_table_node, get_csv_preview_layout, CsvPreview};
use super::textual_attachment_preview_utils::{PreviewError, PreviewStatus, PREVIEW_LIMIT_KB};
use base::{texts, tr};
use css::{Markup, TextualAttachmentPreview as styles};
use icons::{Weight, WarningCircleIcon};
use markdown::render::render;
use markdown::{MarkdownContext, MarkdownOptions};
use std::rc::Rc;
use ui::components::copy_button::CopyButton;
use ui::components::spinner::{Spinner, SpinnerSize};
use view::prelude::*;

/// Around the text: how much is seen of it, and what stands there while there is none.
#[component]
fn PreviewSurface(
    /// `None` until it is there.
    content: Option<Node>,
    copy_text: Str,
    status: PreviewStatus,
    visible_line_count: usize,
    class_name: &'static str,
    /// What `data-flx` begins with.
    flx: &'static str,
) -> Node {
    let part = |name: &str| Str::from(format!("channel.embeds.attachments.{flx}.{name}"));
    let error = if let PreviewStatus::Error(error) = &status { Some(*error) } else { None };
    let number = match (error, &content) {
        (Some(_), _) => "preview-surface",
        (None, None) => "preview-surface--2",
        (None, Some(_)) => "preview-surface--3",
    };
    let inside = match (error, content) {
        (Some(error), _) => {
            let text = match error {
                PreviewError::Size => tr!("File is too large for inline preview (limit {previewLimitKb} KB).", previewLimitKb = PREVIEW_LIMIT_KB),
                PreviewError::Network => tr!("Unable to load preview."),
            };
            jsx! {
                <div className={styles::previewError} data-flx={part("preview-error")}>
                    <WarningCircleIcon size={16} weight={Weight::Bold} data-flx={part("warning-circle-icon")} />
                    <span data-flx={part("span")}>{text}</span>
                </div>
            }
        }
        (None, None) => jsx! {
            <div className={styles::loadingState} data-flx={part("loading-state")}>
                <Spinner size={SpinnerSize::Small} data-flx={part("spinner")} />
            </div>
        },
        (None, Some(content)) => jsx! {
            <>
                <CopyButton value={copy_text} label={texts::COPY_TEXT} className={styles::previewActions}
                    visibleClassName={styles::previewActionsVisible} buttonClassName={styles::previewActionButton}
                    iconClassName={styles::copyIcon} />
                {content}
            </>
        },
    };
    jsx! {
        <div className={cx![styles::previewSurface, class_name]} data-flx={part(number)}
            style={style! { "--preview-visible-lines" => visible_line_count.max(1).to_string() }}>
            {inside}
        </div>
    }
}

fn viewport_class(is_open: bool, fills: bool) -> Str {
    cx![
        if is_open || fills { styles::previewViewportExpanded } else { styles::previewViewportCollapsed },
        (fills, styles::previewViewportFill),
    ]
}

#[component]
pub fn TextualAttachmentCodePanel(
    /// Everything there is to copy; `None` until it is loaded.
    text_content: Option<Str>,
    /// Coloured, and as much of it as is shown.
    highlighted_html: Str,
    status: PreviewStatus,
    visible_line_count: usize,
    /// Unfolded, and there is more than what is seen folded.
    is_open: bool,
    fills_available_space: bool,
    wrap_text: bool,
    class_name: &'static str,
) -> Node {
    let content = text_content.is_some().then(|| jsx! {
        <div className={cx![styles::previewViewport, viewport_class(is_open, fills_available_space)]}
            data-flx="channel.embeds.attachments.textual-attachment-code-panel.preview-viewport">
            <pre className={cx![styles::previewCode, (wrap_text, styles::previewCodeWrap), (fills_available_space, styles::previewCodeFill)]}
                data-flx="channel.embeds.attachments.textual-attachment-code-panel.preview-code">
                <code className="hljs" dangerouslySetInnerHTML={highlighted_html}
                    data-flx="channel.embeds.attachments.textual-attachment-code-panel.hljs" />
            </pre>
        </div>
    });
    jsx! {
        <PreviewSurface content={content} copyText={text_content.unwrap_or_default()} status={status}
            visibleLineCount={visible_line_count} className={class_name} flx="textual-attachment-code-panel" />
    }
}

#[component]
pub fn CsvAttachmentTablePanel(
    text_content: Option<Str>,
    preview: Option<Rc<CsvPreview>>,
    max_rows: usize,
    status: PreviewStatus,
    visible_line_count: usize,
    is_expanded: bool,
    is_open: bool,
    fills_available_space: bool,
    class_name: &'static str,
) -> Node {
    let table = use_memo((preview.clone(), max_rows, is_expanded), || {
        let preview = preview?;
        let layout = get_csv_preview_layout(&preview, max_rows);
        let columns = (layout.hidden_column_count > 0)
            .then(|| tr!("{count, plural, one {... (# column left)} other {... (# columns left)}}", count = layout.hidden_column_count));
        let rows = (is_expanded && layout.hidden_row_count > 0)
            .then(|| tr!("{count, plural, one {... (# row left)} other {... (# rows left)}}", count = layout.hidden_row_count));
        Some(Rc::new(build_csv_table_node(&preview, layout, columns.as_deref(), rows.as_deref())))
    });
    let content = table.map(|table| {
        let options = MarkdownOptions { disable_interactions: true, ..MarkdownOptions::of(MarkdownContext::StandardWithoutJumbo) };
        jsx! {
            <div className={cx![styles::csvTableViewport, viewport_class(is_open, fills_available_space)]}
                data-flx="channel.embeds.attachments.csv-attachment-table-panel.csv-table-viewport">
                <div className={cx![Markup::markup, styles::csvTableMarkup]}
                    data-flx="channel.embeds.attachments.csv-attachment-table-panel.csv-table-markup">
                    {render(std::slice::from_ref(&*table), &options)}
                </div>
            </div>
        }
    });
    jsx! {
        <PreviewSurface content={content} copyText={text_content.unwrap_or_default()} status={status}
            visibleLineCount={visible_line_count} className={class_name} flx="csv-attachment-table-panel" />
    }
}
