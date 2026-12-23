// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/Autocomplete.tsx

use super::autocomplete_emoji::autocomplete_emoji;
use super::autocomplete_gif::AutocompleteGif;
use super::autocomplete_lists::{autocomplete_channel, autocomplete_command, autocomplete_meme, autocomplete_sticker};
use super::autocomplete_mention::AutocompleteMention;
use super::autocomplete_types::{AutocompleteList, AutocompleteOption, AutocompleteType};
use base::{texts, tr};
use css::Autocomplete as styles;
use editor::composer::composer_typeahead_plugin::SuggestionMenu;
use std::rc::Rc;
use ui::state::modal::modals;
use ui_base::floating::{
    flip, offset, size, use_floating, Align, AutoUpdate, FloatingOptions, FloatingPortal, Placement, Reference, Side,
};
use ui_base::hooks::use_list_navigation;
use ui_base::overlay::portal_host::use_portal_host;
use ui_base::scroller::{use_scroller, Reveal, Scroller};
use view::prelude::*;

const ATTACHED_AUTOCOMPLETE_GAP: f64 = 4.0;

fn heading(kind: AutocompleteType, options: &[AutocompleteOption]) -> Option<Str> {
    let has = |wanted: fn(&AutocompleteOption) -> bool| options.iter().any(wanted);
    Some(match kind {
        AutocompleteType::Mention if has(|option| matches!(option, AutocompleteOption::Member(_))) => tr!(texts::MEMBERS),
        AutocompleteType::Mention if has(|option| matches!(option, AutocompleteOption::User(_))) => tr!("Users"),
        AutocompleteType::Mention if has(|option| matches!(option, AutocompleteOption::Role(_))) => tr!(texts::ROLES),
        AutocompleteType::Mention => tr!(texts::MENTIONS),
        AutocompleteType::Channel => tr!("Channels"),
        AutocompleteType::Command => tr!("Commands"),
        AutocompleteType::CommandChoice => tr!("Choices"),
        AutocompleteType::CommandOptionalAdd => tr!("Optional arguments"),
        AutocompleteType::Meme => tr!(texts::MEDIA),
        AutocompleteType::Sticker => tr!(texts::STICKERS),
        AutocompleteType::Emoji | AutocompleteType::Gif => return None,
    })
}

fn is_covered_by_modal(reference: &HtmlElement) -> bool {
    let Some(document) = reference.owner_document().filter(|document| modals().has_modal_open(document)) else { return false };
    let Ok(dialogs) = document.query_selector_all(r#"[role="dialog"][aria-modal="true"]"#) else { return false };
    let top = dialogs.length().checked_sub(1).and_then(|last| dialogs.item(last));
    !top.is_some_and(|top| top.contains(Some(reference)))
}

/// The suggestions above the field, as wide as the field. Its keys are those of the field.
#[component]
pub fn Autocomplete(
    kind: AutocompleteType,
    options: Rc<Vec<AutocompleteOption>>,
    menu: SuggestionMenu,
    reference_element: Option<HtmlElement>,
    listbox_id: Str,
) -> Node {
    let count = options.len();
    let hovering = use_list_navigation(count, 0);
    let rows = use_ref(Vec::<Option<HtmlElement>>::new);
    let scroller = use_scroller();
    let selected = menu.selected_index;
    let gap = menu.main_axis_offset.map_or(ATTACHED_AUTOCOMPLETE_GAP, f64::from);
    let floating = use_floating(FloatingOptions {
        open: Some(true),
        placement: Placement { side: Side::Top, align: Some(Align::Start) },
        while_mounted: Some(AutoUpdate::default()),
        reference: reference_element.clone().map(|element| Reference::Element(element.into())),
        middleware: vec![
            offset(gap),
            flip(16.0),
            size(16.0, |at, _| {
                let style = at.floating.unchecked_ref::<HtmlElement>().style();
                let _ = style.set_property("width", &format!("{}px", at.rects.reference.width));
            }),
        ],
        ..FloatingOptions::default()
    });
    use_effect(count, move || {
        rows.update(|rows| rows.truncate(count));
        hovering.reset();
    });
    use_effect((selected, count), move || {
        let row = rows.with(|rows| rows.get(selected).cloned().flatten())?;
        Some(Frame::next(move |_| scroller.reveal_element(&row, Reveal { padding: 32.0, ..Reveal::default() })))
    });
    let root = use_portal_host();
    if reference_element.as_ref().is_some_and(is_covered_by_modal) {
        return Node::Empty;
    }
    let list = AutocompleteList {
        options: options.clone(),
        on_select: menu.on_select,
        keyboard_focus_index: selected,
        hover_index: hovering.hover_index(),
        on_mouse_enter: Callback::new(move |index| hovering.mouse_enter(index)),
        on_mouse_leave: Callback::<()>::new(move |()| hovering.mouse_leave()),
        rows,
        listbox_id: listbox_id.clone(),
    };
    let heading = heading(kind, &options).map(|heading| jsx! {
        <div className={styles::sectionHeading} aria-hidden="true" data-flx="channel.autocomplete.section-heading">{heading}</div>
    });
    let suggestions = match kind {
        AutocompleteType::Gif => jsx! { <AutocompleteGif list={list} /> },
        AutocompleteType::Channel => autocomplete_channel(&list),
        AutocompleteType::Command | AutocompleteType::CommandChoice | AutocompleteType::CommandOptionalAdd => autocomplete_command(&list),
        AutocompleteType::Emoji => autocomplete_emoji(&list),
        AutocompleteType::Meme => autocomplete_meme(&list),
        AutocompleteType::Sticker => autocomplete_sticker(&list),
        AutocompleteType::Mention => jsx! { <AutocompleteMention list={list} /> },
    };
    let shown = if kind == AutocompleteType::Gif {
        suggestions
    } else {
        jsx! {
            <Scroller handle={scroller} className={styles::scroller} key="autocomplete-scroller" data-flx="channel.autocomplete.scroller">
                {heading}{suggestions}
            </Scroller>
        }
    };
    jsx! {
        <FloatingPortal root={root}>
            <div ref={floating.set_floating.clone()} style={floating.styles()} className={cx![styles::container, styles::containerAttached]}
                role="listbox" id={listbox_id} aria-label={tr!("Suggestions")} data-flx="channel.autocomplete.container.key-down">
                {shown}
            </div>
        </FloatingPortal>
    }
}
