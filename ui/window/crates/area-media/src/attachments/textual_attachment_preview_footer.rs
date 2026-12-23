// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/embeds/attachments/TextualAttachmentPreviewFooter.tsx,
// TextualAttachmentLanguageCombobox.tsx and TextualPreviewContextMenu.tsx

use crate::messaging::media_dimension_config::format_file_size;
use base::wire::Attachment;
use base::{texts, tr};
use css::TextualAttachmentPreview as styles;
use icons::{ArrowsOutIcon, CaretDownIcon, CodeIcon, DotsThreeIcon, DownloadSimpleIcon, Weight};
use markdown::highlight::{highlight_language_options, HighlightLanguageOption};
use state::messaging::textual_preview::textual_preview;
use std::rc::Rc;
use ui::action_menu::{CheckboxItem, MenuGroup, MenuItem};
use ui::combobox::{ComboboxOption, SearchCombobox, SearchComboboxClasses};
use ui::theme::rem_from_px;
use ui_base::focus_ring::FocusRing;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

const CLASSES: SearchComboboxClasses = SearchComboboxClasses {
    trigger: styles::controlButton,
    positioner: styles::languagePositioner,
    popup: styles::languagePopup,
    search_wrap: styles::languageSearchWrap,
    search_input: styles::languageSearchInput,
    empty: styles::languageEmpty,
    list: styles::languageList,
    item: styles::languageItem,
    item_highlighted: styles::languageItemHighlighted,
    item_selected: styles::languageItemSelected,
    item_indicator: styles::languageItemIndicator,
};

#[component]
pub fn TextualPreviewContextMenu(on_download: Callback, show_wrap_text: bool) -> Node {
    let wrap_text = textual_preview().wrap_text();
    let icon = jsx! {
        <DownloadSimpleIcon size={rem_from_px(16.0)} weight={Weight::Regular}
            data-flx="channel.embeds.attachments.textual-preview-context-menu.download-simple-icon" />
    };
    jsx! {
        <MenuGroup data-flx="channel.embeds.attachments.textual-preview-context-menu.menu-group">
            <MenuItem icon={icon} onClick={on_download} data-flx="channel.embeds.attachments.textual-preview-context-menu.menu-item.download">
                {texts::DOWNLOAD}
            </MenuItem>
            {show_wrap_text.then(|| jsx! {
                <CheckboxItem checked={wrap_text} onCheckedChange={|_: bool| textual_preview().toggle_wrap_text()}
                    data-flx="channel.embeds.attachments.textual-preview-context-menu.checkbox-item">
                    {tr!("Wrap text")}
                </CheckboxItem>
            })}
        </MenuGroup>
    }
}

#[component]
fn LanguageCombobox(default_search_query: Str, selected_language: Str, on_select_language: Callback<Str>) -> Node {
    // What the file most likely is stands first.
    let languages: Rc<Vec<HighlightLanguageOption>> = use_memo(default_search_query.clone(), || {
        let wanted = default_search_query.trim().to_lowercase();
        let mut languages = highlight_language_options();
        if !wanted.is_empty() {
            languages.sort_by_key(|language| language.code != wanted && language.canonical_code != wanted);
        }
        Rc::new(languages)
    });
    let options = use_memo(languages.clone(), || {
        Rc::new(languages.iter().map(|language| ComboboxOption::new(language.code, language.code)).collect::<Vec<_>>())
    });
    let canonical_of = with!((languages) move |option: &ComboboxOption| {
        languages.iter().find(|language| language.code == &*option.label).map_or("", |language| language.canonical_code)
    });
    let filter = Callback::new(with!((canonical_of) move |(option, query): (ComboboxOption, Str)| {
        let query = query.trim().to_lowercase();
        option.label.contains(&query) || canonical_of(&option).contains(&query)
    }));
    let render_option = Callback::new(move |option: ComboboxOption| {
        let canonical = canonical_of(&option);
        jsx! {
            <span className={styles::languageOptionContent} data-flx="channel.embeds.attachments.textual-attachment-language-combobox.option-content">
                <span className={styles::languageOptionCode} data-flx="channel.embeds.attachments.textual-attachment-language-combobox.option-code">
                    {&option.label}
                </span>
                {(canonical != &*option.label).then(|| jsx! {
                    <span className={styles::languageOptionCanonical}
                        data-flx="channel.embeds.attachments.textual-attachment-language-combobox.option-canonical">
                        {canonical}
                    </span>
                })}
            </span>
        }
    });
    jsx! {
        <SearchCombobox options={options} value={Some(selected_language)} onChange={on_select_language} filter={filter}
            renderOption={render_option} triggerLabel={tr!("Change language")} popupLabel={tr!("Syntax highlighting")}
            placeholder={tr!("Search language code…")} emptyMessage={tr!("No results found")} classes={CLASSES}
            flx="channel.embeds.attachments.textual-attachment-language-combobox"
        >
            <CodeIcon size={rem_from_px(18.0)} weight={Weight::Regular}
                data-flx="channel.embeds.attachments.textual-attachment-language-combobox.code-icon" />
        </SearchCombobox>
    }
}

/// The language of the file and what happens when another is chosen.
#[derive(Clone, PartialEq)]
pub struct LanguageChoice {
    pub inferred: Str,
    pub selected: Str,
    pub on_select: Callback<Str>,
}

#[component]
pub fn TextualAttachmentPreviewFooter(
    attachment: Attachment,
    is_csv: bool,
    is_expanded: bool,
    line_count: usize,
    language: LanguageChoice,
    on_more_options: Callback<MouseEvent>,
    on_open_fullscreen: Option<Callback>,
    /// There when it can be unfolded.
    on_toggle_expanded: Option<Callback>,
) -> Node {
    let expand_label = match (is_csv, is_expanded) {
        (true, true) => tr!("{count, plural, one {Collapse (# row)} other {Collapse (# rows)}}", count = line_count),
        (true, false) => tr!("{count, plural, one {Expand (# row)} other {Expand (# rows)}}", count = line_count),
        (false, true) => tr!("{count, plural, one {Collapse (# line)} other {Collapse (# lines)}}", count = line_count),
        (false, false) => tr!("{count, plural, one {Expand (# line)} other {Expand (# lines)}}", count = line_count),
    };
    let fullscreen_label = tr!("View whole file");
    let file_size = format_file_size(attachment.size);
    jsx! {
        <div className={styles::footer} data-flx="channel.embeds.attachments.textual-attachment-preview-footer.footer">
            {on_toggle_expanded.map(|toggle| jsx! {
                <Tooltip text={expand_label.clone()} data-flx="channel.embeds.attachments.textual-attachment-preview-footer.tooltip">
                    <FocusRing offset={-2.0} data-flx="channel.embeds.attachments.textual-attachment-preview-footer.focus-ring">
                        <button type="button" className={styles::expandButton} onClick={toggle} aria-label={expand_label}
                            aria-expanded={if is_expanded { "true" } else { "false" }}
                            data-flx="channel.embeds.attachments.textual-attachment-preview-footer.expand-button.toggle-expanded"
                        >
                            <CaretDownIcon size={18} weight={Weight::Bold}
                                className={cx![styles::expandIcon, (is_expanded, styles::expandIconExpanded)]}
                                data-flx="channel.embeds.attachments.textual-attachment-preview-footer.expand-icon" />
                        </button>
                    </FocusRing>
                </Tooltip>
            })}
            <div className={styles::fileSection} data-flx="channel.embeds.attachments.textual-attachment-preview-footer.file-section">
                <div className={styles::fileMeta} data-flx="channel.embeds.attachments.textual-attachment-preview-footer.file-meta">
                    <span className={styles::fileName} data-flx="channel.embeds.attachments.textual-attachment-preview-footer.file-name">
                        {&attachment.filename}
                    </span>
                    <span className={styles::fileSize} data-flx="channel.embeds.attachments.textual-attachment-preview-footer.file-size">
                        {file_size}
                    </span>
                </div>
            </div>
            <div className={styles::footerActions} data-flx="channel.embeds.attachments.textual-attachment-preview-footer.footer-actions">
                {(!is_csv).then(|| jsx! {
                    <LanguageCombobox defaultSearchQuery={language.inferred} selectedLanguage={language.selected} onSelectLanguage={language.on_select} />
                })}
                {on_open_fullscreen.map(|open| jsx! {
                    <Tooltip text={fullscreen_label.clone()} data-flx="channel.embeds.attachments.textual-attachment-preview-footer.tooltip--2">
                        <FocusRing offset={-2.0} data-flx="channel.embeds.attachments.textual-attachment-preview-footer.focus-ring--3">
                            <button type="button" className={styles::controlButton} onClick={open} aria-label={fullscreen_label}
                                data-flx="channel.embeds.attachments.textual-attachment-preview-footer.control-button.open-fullscreen"
                            >
                                <ArrowsOutIcon size={18} weight={Weight::Regular}
                                    data-flx="channel.embeds.attachments.textual-attachment-preview-footer.arrows-out-icon" />
                            </button>
                        </FocusRing>
                    </Tooltip>
                })}
                <Tooltip text={texts::MORE_OPTIONS} data-flx="channel.embeds.attachments.textual-attachment-preview-footer.tooltip--3">
                    <FocusRing offset={-2.0} data-flx="channel.embeds.attachments.textual-attachment-preview-footer.focus-ring--4">
                        <button type="button" className={styles::controlButton} onClick={on_more_options} aria-label={texts::MORE_OPTIONS}
                            data-flx="channel.embeds.attachments.textual-attachment-preview-footer.control-button.more-options"
                        >
                            <DotsThreeIcon size={18} weight={Weight::Bold}
                                data-flx="channel.embeds.attachments.textual-attachment-preview-footer.dots-three-icon" />
                        </button>
                    </FocusRing>
                </Tooltip>
            </div>
        </div>
    }
}
