// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/message_search_bar/MessageSearchBar.tsx

use super::autocomplete_option::Rows;
use super::sections::render_suggestions;
use super::use_message_search_autocomplete::use_message_search_autocomplete;
use crate::rules::channel_search::{channel_search, get_channel_search_context_id};
use crate::rules::search_query_tokens::tokenize;
use crate::rules::search_scope_options::{get_scope_options, scope_icon};
use crate::rules::search_utils::Scope;
use base::tr;
use css::MessageSearchBar as styles;
use editor::core::wide::Wide;
use editor::search::lexical_search_input::{LexicalSearchInput, LexicalSearchInputHandle};
use editor::search::search_editor_model::{should_show_search_input_counter, SEARCH_INPUT_MAX_LENGTH};
use editor::search::search_token_node::SearchTokenizer;
use icons::{Icon, MagnifyingGlassIcon, Weight, XIcon};
use state::Channel;
use std::rc::Rc;
use ui::action_menu::{MenuGroup, MenuItemRadio};
use ui::character_counter::CharacterCounter;
use ui::state::keyboard_mode;
use ui::commands::context_menu_commands;
use ui::tooltip::Tooltip;
use ui::utils::password_manager_autocomplete::password_manager_ignore_attributes;
use ui_base::floating::{
    flip, offset, size, use_floating, Align, AutoUpdate, FloatingOptions, FloatingPortal, Placement, Side,
};
use ui_base::overlay::portal_host::use_portal_host;
use ui_base::theme::rem_from_px;
use view::prelude::*;
use view::web::HtmlElement;

/// The scopes to choose from; `flx` names the menu.
pub fn open_scope_menu(event: &MouseEvent, channel: &Channel, active: Scope, flx: &'static str, choose: impl Fn(Scope) + Clone + 'static) {
    let options = get_scope_options(Some(channel));
    context_menu_commands::open_from_element_bottom_right(event, move |_| {
        let items = options.iter().cloned().map(|(scope, label)| {
            let choose = choose.clone();
            jsx! {
                <MenuItemRadio key={format!("{scope:?}")} selected={scope == active} closeOnSelect onSelect={move || choose(scope)}
                    icon={jsx! { <Icon icon={scope_icon(scope)} size={16} weight={Weight::Bold} /> }}
                    data-flx={format!("{flx}.menu-item-radio.scope-select")}>
                    {label}
                </MenuItemRadio>
            }
        });
        let items: Vec<Node> = items.collect();
        jsx! { <MenuGroup data-flx={format!("{flx}.menu-group")}>{items}</MenuGroup> }
    }, Default::default());
}

#[component]
pub fn MessageSearchBar(channel: Rc<Channel>, high_contrast: bool, focus: Ref<Option<Callback>>) -> Node {
    let context_id = get_channel_search_context_id(&channel);
    let context = channel_search().get_context(context_id);
    let scopes = get_scope_options(Some(&channel));
    let active_scope = context.scope.get();
    let fallback = scopes.first().map_or(Scope::Current, |(scope, _)| *scope);
    let is_offered = scopes.iter().any(|(scope, _)| *scope == active_scope);
    use_effect((is_offered, context_id), with!((context) move || {
        if !is_offered {
            context.scope.set(fallback);
        }
    }));
    let label = scopes.iter().find(|(scope, _)| *scope == active_scope).or(scopes.first()).map(|(_, label)| label.clone());
    let scope_tooltip = label.map_or_else(|| tr!("Search scope"), |label| tr!("Search scope: {label}", label = label));

    let search = use_message_search_autocomplete(channel.clone(), context_id, context.clone());
    let listbox_id = Str::from(format!("message-search-listbox-{}", channel.id));
    let value = context.query.get();
    let total = search.options.len();
    let is_open = search.is_focused.get() && search.kind.get().is_some();
    let is_popout_open = is_open && total > 0;
    let rows = Rows {
        selected: search.keyboard_focus_index(),
        hovered: search.hover_index(),
        search: search.clone(),
        listbox_id: listbox_id.clone(),
    };
    let floating = use_floating(FloatingOptions {
        open: Some(is_open),
        placement: Placement { side: Side::Bottom, align: Some(Align::Start) },
        while_mounted: Some(AutoUpdate::default()),
        middleware: vec![
            offset(8.0),
            flip(16.0),
            size(16.0, |at, _| {
                let window = dom::window().inner_width().ok().and_then(|width| width.as_f64()).unwrap_or(0.0);
                let width = (window - 32.0).min(480.0).min(at.rects.reference.width.max(380.0));
                let _ = at.floating.unchecked_ref::<HtmlElement>().style().set_property("width", &format!("{width}px"));
            }),
        ],
        ..FloatingOptions::default()
    });
    let portal_root = use_portal_host();

    let input = search.input;
    let active_option = (is_popout_open && rows.selected >= 0).then(|| format!("{listbox_id}-opt-{}", rows.selected));
    let hint_id = format!("{listbox_id}-hint");
    let status_id = format!("{listbox_id}-status");
    let active_status_id = format!("{listbox_id}-active-status");
    let mut aria = password_manager_ignore_attributes()
        .set("data-flx", "channel.message-search-bar.message-search-bar.input.text")
        .set("aria-autocomplete", "list")
        .set("aria-haspopup", "listbox")
        .set("aria-expanded", if is_open { "true" } else { "false" })
        .set("aria-keyshortcuts", "ArrowDown ArrowUp Enter Escape")
        .set("aria-describedby", format!("{status_id} {active_status_id} {hint_id}"));
    if is_open {
        aria = aria.set("aria-controls", listbox_id.clone());
    }
    if let Some(option) = active_option {
        aria = aria.set("aria-activedescendant", option);
    }
    let status = if is_popout_open {
        tr!("{count, plural, one {# suggestion available} other {# suggestions available}}", count = total)
    } else {
        Str::default()
    };
    let active_status = if is_popout_open && rows.selected >= 0 {
        tr!("Suggestion {position} of {total}", position = rows.selected + 1, total = total)
    } else {
        Str::default()
    };
    let open_menu = with!((context, channel) move |event: MouseEvent| {
        let context = context.clone();
        let flx = "channel.message-search-bar.message-search-bar.handle-scope-menu-open";
        open_scope_menu(&event, &channel, active_scope, flx, move |scope| context.scope.set(scope));
    });
    let guild_id = channel.guild_id;
    let tokenizer: SearchTokenizer = Rc::new(|query| tokenize(query).chips);
    let field = jsx! {
        <LexicalSearchInput
            inputRef={move |handle: Option<LexicalSearchInputHandle>| {
                focus.set(handle.clone().map(|handle| Callback::new(move |()| handle.focus())));
                input.set(handle);
            }}
            value={value.clone()}
            tokenize={tokenizer}
            placeholder={tr!("Search messages")}
            role="combobox"
            isAutocompleteOpen={is_popout_open}
            onValueChange={with!((search) move |value: Wide| search.handle_input_value_change(value))}
            onMouseDown={with!((search) move || search.suppress_auto_open.set(false))}
            onKeyDown={with!((search) move |event: KeyboardEvent| search.handle_key_down(&event))}
            onFocus={with!((search) move || {
                search.is_focused.set(true);
                if keyboard_mode().enabled() {
                    search.suppress_auto_open.set(false);
                }
            })}
            onBlur={with!((search, context) move || {
                search.is_focused.set(false);
                if context.is_active.get() && context.query.get().trim().is_empty() {
                    context.close();
                }
            })}
            ariaProps={aria}
        />
    };
    let clear = with!((search, context) move || {
        context.close();
        search.reset_selected_index();
        if let Some(input) = input.get() {
            input.focus();
        }
    });
    jsx! {
        <>
            <div ref={floating.set_reference.clone()} className={styles::anchor}
                data-flx="channel.message-search-bar.message-search-bar.anchor">
                <div className={cx![styles::inputContainer, (high_contrast, styles::inputContainerOnCall)]}
                    data-flx="channel.message-search-bar.message-search-bar.input-container">
                    <Tooltip text={scope_tooltip.clone()} position={Side::Bottom}
                        data-flx="channel.message-search-bar.message-search-bar.tooltip">
                        <button type="button" className={styles::scopeButton} onClick={open_menu} aria-label={scope_tooltip}
                            data-flx="channel.message-search-bar.message-search-bar.scope-button.scope-menu-open">
                            <MagnifyingGlassIcon className={styles::searchIcon} weight={Weight::Bold}
                                data-flx="channel.message-search-bar.message-search-bar.search-icon" />
                            {(active_scope != Scope::Current).then(|| jsx! {
                                <span className={styles::scopeBadge}
                                    data-flx="channel.message-search-bar.message-search-bar.scope-badge">
                                    <Icon icon={scope_icon(active_scope)} size={rem_from_px(8.0)} weight={Weight::Bold}
                                        data-flx="channel.message-search-bar.message-search-bar.scope-icon-component" />
                                </span>
                            })}
                        </button>
                    </Tooltip>
                    {field}
                    {should_show_search_input_counter(value.len()).then(|| jsx! {
                        <CharacterCounter currentLength={i64::from(value.len())} maxLength={i64::from(SEARCH_INPUT_MAX_LENGTH)} />
                    })}
                    {(!value.is_empty()).then(|| jsx! {
                        <button type="button"
                            onMouseDown={|event: MouseEvent| {
                                if event.button() == 0 {
                                    event.prevent_default();
                                }
                            }}
                            onClick={clear}
                            className={styles::clearButton}
                            aria-label={tr!("Clear search")}
                            data-flx="channel.message-search-bar.message-search-bar.clear-button">
                            <XIcon weight={Weight::Bold} className={styles::optionMetaIcon}
                                data-flx="channel.message-search-bar.message-search-bar.option-meta-icon" />
                        </button>
                    })}
                </div>
                <span id={hint_id} className={styles::srOnly} data-flx="channel.message-search-bar.message-search-bar.shortcuts-hint">
                    {tr!("Arrow keys review suggestions. Enter selects, Escape clears, Tab moves on.")}
                </span>
                <span id={status_id} role="status" aria-live="polite" aria-atomic="true" className={styles::srOnly}
                    data-flx="channel.message-search-bar.message-search-bar.suggestions-status">
                    {status}
                </span>
                <span id={active_status_id} role="status" aria-live="polite" aria-atomic="true" className={styles::srOnly}
                    data-flx="channel.message-search-bar.message-search-bar.active-suggestion-status">
                    {active_status}
                </span>
            </div>
            {is_popout_open.then(|| jsx! {
                <FloatingPortal root={portal_root}>
                    <div ref={floating.set_floating.clone()} role="presentation"
                        style={floating.styles().with("visibility", if floating.is_positioned { "visible" } else { "hidden" })}
                        className={styles::popoutContainer}
                        onPointerDown={|event: PointerEvent| {
                            if event.button() == 0 {
                                event.prevent_default();
                            }
                        }}
                        data-flx="channel.message-search-bar.message-search-bar.popout-container">
                        <div className={styles::popoutInner} data-flx="channel.message-search-bar.message-search-bar.popout-inner">
                            <div className={cx![styles::flex, styles::flexCol]}
                                data-flx="channel.message-search-bar.message-search-bar.flex">
                                <div id={listbox_id} role="listbox" aria-label={tr!("Search suggestions")} className={styles::list}
                                    data-flx="channel.message-search-bar.message-search-bar.list">
                                    {render_suggestions(&rows, guild_id)}
                                </div>
                            </div>
                        </div>
                    </div>
                </FloatingPortal>
            })}
        </>
    }
}
