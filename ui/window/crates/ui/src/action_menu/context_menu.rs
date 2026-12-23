// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/ContextMenu.tsx

use crate::accessibility::accessibility;
use super::menu::{self, Rect, Sides};
use crate::state::context_menu::{context_menu, ContextMenu as OpenMenu, MenuAlign};
use crate::state::{layer_manager, LayerType};
use crate::Scroller;
use css::ContextMenu as styles;
use std::cell::Cell;
use ui_base::floating::Placement;
use ui_base::overlay::dismiss_guard::was_pointer_down_inside;
use ui_base::overlay::portal_host::resolve_portal_host;
use ui_base::overlay::{use_portal_host, PORTAL_HOST};
use ui_base::utils::window_focus_interaction_guard::can_use_window_focused_hover_controls;
use view::prelude::*;

const EDGE_PADDING: f64 = 12.0;
const MENU_OFFSET: f64 = 4.0;
const SUBMENU_OFFSET: f64 = 10.0;
const ITEMS: &str = "[role=\"menuitem\"]:not([aria-disabled=\"true\"]):not([data-disabled]), [role=\"menuitemcheckbox\"]:not([aria-disabled=\"true\"]):not([data-disabled]), [role=\"menuitemradio\"]:not([aria-disabled=\"true\"]):not([data-disabled])";

pub(super) static CLOSE: Context<Option<Callback>> = Context::new(|| None);
static SUBMENU_DEPTH: Context<u32> = Context::new(|| 0);

/// Closes the menu around; does nothing outside of one.
pub fn use_context_menu_close() -> Callback {
    let close = use_context(&CLOSE);
    use_memo(close.clone(), move || close.unwrap_or_else(|| Callback::new(|()| {})))
}

fn hover_guard() -> Attrs {
    let stop = |event: AnyEvent| {
        if !can_use_window_focused_hover_controls() {
            event.stop_propagation();
        }
    };
    ["mousemove", "mouseover", "pointermove", "pointerover"]
        .into_iter()
        .fold(Attrs::new(), |attrs, name| attrs.on_capture(name, stop))
}

/// From fluxer_app/src/features/app/hooks/useAntiShiftFloating.ts: the title bar of the system is no place for a menu.
fn boundary_padding() -> Sides {
    let bar = dom::document().query_selector("[data-native-titlebar]").ok().flatten();
    let bar = bar.map(|bar| bar.get_bounding_client_rect()).filter(|bar| bar.height() > 0.0 && bar.bottom() > 0.0);
    let inset = bar.map_or(0.0, |bar| bar.bottom());
    Sides { top: EDGE_PADDING + inset, ..Sides::all(EDGE_PADDING) }
}

/// A point, or one that moves along with an element.
fn point_anchor(open: &OpenMenu) -> impl Fn() -> Rect + 'static {
    let (x, y, target) = (open.x, open.y, open.target.clone());
    let tracks = open.config.track_dynamic_position == Some(true);
    let distance = Cell::new(None);
    move || {
        let Some(target) = target.as_ref().filter(|target| tracks && target.is_connected()) else {
            return Rect { x, y, ..Rect::default() };
        };
        let rect = target.get_bounding_client_rect();
        let (dx, dy) = distance.get().unwrap_or((x - rect.left(), y - rect.top()));
        distance.set(Some((dx, dy)));
        Rect { x: rect.left() + dx, y: rect.top() + dy, ..Rect::default() }
    }
}

/// Follows the stores the menu reads, by itself.
#[component]
fn ReactiveMenuContent(render: Callback<(), Node>) -> Node {
    render.run()
}

/// The letter that stands beside an item picks it.
fn pick_by_letter(menu: &HtmlElement, event: &KeyboardEvent) {
    let target = event.target_element();
    let is_text = target.as_ref().is_some_and(|target| {
        matches!(target.tag_name().as_str(), "INPUT" | "TEXTAREA")
            || target.dyn_ref::<HtmlElement>().is_some_and(HtmlElement::is_content_editable)
    });
    let key = event.key();
    if is_text || key.encode_utf16().count() != 1 || event.ctrl_key() || event.meta_key() || event.alt_key() {
        return;
    }
    let key = key.to_lowercase();
    let Ok(items) = menu.query_selector_all(ITEMS) else { return };
    let find = |item: &HtmlElement, class: &str| {
        item.query_selector(&format!(".{class}")).ok().flatten().and_then(|element| element.text_content())
    };
    for item in (0..items.length()).filter_map(|n| items.get(n)?.dyn_into::<HtmlElement>().ok()) {
        let own = item.get_attribute("data-menu-shortcut").map(|own| own.to_lowercase().trim().to_owned());
        let shown = || find(&item, styles::itemShortcut).or_else(|| find(&item, styles::itemShortcutHidden));
        let letter = own.filter(|own| !own.is_empty()).or_else(|| Some(shown()?.to_lowercase().trim().to_owned()));
        if letter.as_ref() == Some(&key) {
            event.prevent_default();
            event.stop_propagation();
            let options = web::FocusOptions::new();
            options.set_prevent_scroll(true);
            let _ = item.focus_with_options(&options);
            item.click();
            return;
        }
    }
}

#[component]
fn RootContextMenu(open: OpenMenu) -> Node {
    let portal_host = use_portal_host();
    let popup = use_ref(|| None::<HtmlElement>);
    let host = match open.target.as_ref().and_then(|target| target.owner_document()) {
        Some(document) if document != dom::document() => document.body().unwrap_or_else(dom::body),
        _ => resolve_portal_host(portal_host),
    };
    let close = use_callback(open.id.clone(), with!((open) move |()| context_menu().close_by_id(&open.id)));
    let anchor = use_memo((), with!((open) move || {
        let anchor = point_anchor(&open);
        Callback::new(move |()| anchor())
    }));
    use_effect((), with!((open, close, host) move || {
        layer_manager().add_layer(LayerType::ContextMenu, open.id.clone(), Some(close), host.owner_document());
        move || layer_manager().remove_layer(LayerType::ContextMenu, &open.id)
    }));
    let placement = match open.config.align.unwrap_or_default() {
        MenuAlign::TopLeft => Placement::BOTTOM_START,
        MenuAlign::TopRight => Placement::BOTTOM_END,
        MenuAlign::BottomLeft => Placement::TOP_START,
        MenuAlign::BottomRight => Placement::TOP_END,
    };
    let pressed = open.config.on_backdrop_mouse_down.clone();
    let press_backdrop = move |event: MouseEvent| {
        if !was_pointer_down_inside(popup.get().as_deref()) && pressed.as_ref().is_some_and(|run| run.call(event.clone())) {
            event.prevent_default();
            event.stop_propagation();
        }
    };
    let click_backdrop = with!((close) move || {
        if !was_pointer_down_inside(popup.get().as_deref()) {
            close.run();
        }
    });
    let key_down = move |event: KeyboardEvent| {
        if let Some(popup) = popup.get() {
            pick_by_letter(&popup, &event);
        }
    };
    let content = {
        let (render, close) = (open.render.clone(), close.clone());
        jsx! {
            <Scroller className={styles::menuScroller} contentClassName={styles::menuScrollerContent} overflow={crate::ScrollOverflow::Auto}
                fade={false} data-flx="ui.action-menu.context-menu.menu-scroller">
                <ReactiveMenuContent render={move || render.call(close.clone())} />
            </Scroller>
        }
    };
    let content = PORTAL_HOST.provide(Some(Some(host.clone())), CLOSE.provide(Some(close.clone()), content));
    jsx! {
        <menu::Root onClose={close}>
            <menu::Portal container={Some(host)} data-flx="ui.action-menu.context-menu.portal">
                <menu::Backdrop className={styles::backdrop} onMouseDown={press_backdrop} onClick={click_backdrop}
                    data-flx="ui.action-menu.context-menu.backdrop" />
                <menu::Positioner anchor={Some(anchor)} placement={placement} offset={MENU_OFFSET}
                    padding={boundary_padding()} className={styles::contextMenuPositioner}
                    data-flx="ui.action-menu.context-menu.positioner">
                    <menu::Popup ref={popup} aria-label={base::tr!("Context menu")} data-context-menu-root="true"
                        className={styles::contextMenu} onKeyDown={key_down} {..hover_guard()}
                        data-flx="ui.action-menu.context-menu.popup">
                        {content}
                    </menu::Popup>
                </menu::Positioner>
            </menu::Portal>
        </menu::Root>
    }
}

#[component]
pub fn SelectableMenuItem(
    /// Any number can be on, else one of several.
    multiple: bool,
    selected: bool,
    on_action: Callback,
    is_disabled: bool,
    should_close_on_select: bool,
    class_name: Option<Str>,
    text_value: Str,
    children: Node,
    #[rest] rest: Attrs,
) -> Node {
    let key = use_id();
    let close = use_context_menu_close();
    let rest = rest.without(&["data-flx"]);
    let act = move || {
        if !is_disabled {
            on_action.run();
            if should_close_on_select {
                close.run();
            }
        }
    };
    if multiple {
        return jsx! {
            <menu::CheckboxItem checked={selected} onCheckedChange={move |_: bool| act()} disabled={is_disabled}
                className={class_name} label={text_value} {..rest}
                data-flx="ui.action-menu.context-menu.selectable-menu-item.checkbox-item">
                {children}
            </menu::CheckboxItem>
        };
    }
    jsx! {
        <menu::RadioGroup value={selected.then(|| key.clone())} className={styles::selectableSection}
            data-flx="ui.action-menu.context-menu.selectable-menu-item.radio-group">
            <menu::RadioItem value={key} onClick={act} disabled={is_disabled} className={class_name}
                label={text_value} {..rest} data-flx="ui.action-menu.context-menu.selectable-menu-item.radio-item">
                {children}
            </menu::RadioItem>
        </menu::RadioGroup>
    }
}

/// `MenuItem` of `ContextMenu.tsx`, whose `onSelect` is `onClick` here; most menus use `MenuItem.tsx`.
#[component]
pub fn MenuItemPrimitive(
    #[default(Str::default())] label: Str,
    disabled: bool,
    icon: Node,
    danger: bool,
    class_name: Option<Str>,
    children: Node,
    #[default(true)] close_on_select: bool,
    shortcut: Node,
    hint: Node,
    #[rest] mut rest: Attrs,
) -> Node {
    let close = use_context_menu_close();
    let show_shortcuts = accessibility().show_context_menu_shortcuts();
    let has_shortcut = !shortcut.is_empty();
    let show_shortcut = has_shortcut && show_shortcuts;
    let letter = Some(shortcut.text()).filter(|text| text.encode_utf16().count() == 1);
    let is_running = use_ref(|| false);
    let select = rest.take_handler("click");
    let rest = rest.without(&["data-flx"]);
    let click = move |event: MouseEvent| {
        if disabled || is_running.replace(true) {
            return;
        }
        if let Some(select) = &select {
            select.call(event.fired());
        }
        if close_on_select {
            close.run();
        }
        view::queue_microtask(move || is_running.set(false));
    };
    let text = if label.is_empty() { children.text().into() } else { label.clone() };
    let content = if children.is_empty() { jsx! { <>{label}</> } } else { children };
    let class = cx![
        styles::item, class_name, (danger, styles::danger), (disabled, styles::disabled),
        (show_shortcut, styles::itemWithShortcut)
    ];
    let label = if hint.is_empty() {
        jsx! {
            <div className={styles::itemLabel} data-flx="ui.action-menu.context-menu.menu-item.item-label">
                {content}
                {has_shortcut.then(|| jsx! {
                    <span className={if show_shortcut { styles::itemShortcut } else { styles::itemShortcutHidden }}
                        aria-hidden={(!show_shortcut).then_some("true")}
                        data-flx="ui.action-menu.context-menu.menu-item.item-shortcut">
                        {shortcut}
                    </span>
                })}
            </div>
        }
    } else {
        jsx! {
            <div className={styles::itemLabelContainer} data-flx="ui.action-menu.context-menu.menu-item.item-label">
                <div className={styles::itemLabelText} data-flx="ui.action-menu.context-menu.menu-item.item-label-text">{content}</div>
                <div className={styles::itemHint} data-flx="ui.action-menu.context-menu.menu-item.item-hint">{hint}</div>
            </div>
        }
    };
    jsx! {
        <menu::Item onClick={click} disabled={disabled} className={class} label={text} data-menu-shortcut={letter}
            {..rest} data-flx="ui.action-menu.context-menu.menu-item.item">
            {label}
            {(!icon.is_empty() && !show_shortcut).then(|| jsx! {
                <div className={styles::itemIcon} data-flx="ui.action-menu.context-menu.menu-item.item-icon">{icon}</div>
            })}
        </menu::Item>
    }
}

/// An item that opens another menu: `render`, or `children`.
#[component]
pub fn SubMenu(
    label: Str,
    disabled: bool,
    hint: Option<Str>,
    danger: bool,
    children: Node,
    render: Option<Callback<(), Node>>,
    /// The item does something of its own when its label is picked.
    on_trigger_select: Option<Callback>,
    #[rest] rest: Attrs,
) -> Node {
    let portal_host = use_portal_host();
    let depth = use_context(&SUBMENU_DEPTH);
    let container = (depth == 0).then(|| resolve_portal_host(portal_host));
    let select = on_trigger_select.filter(|_| !disabled);
    let click = with!((select) move |event: MouseEvent| {
        let Some(select) = &select else { return };
        event.prevent_default();
        event.stop_propagation();
        select.run();
    });
    let key_down = move |event: KeyboardEvent| {
        let Some(select) = &select else { return };
        if matches!(event.key().as_str(), "Enter" | " ") {
            event.prevent_default();
            event.stop_propagation();
            select.run();
        }
    };
    let content = render.map_or(children, |render| jsx! { <ReactiveMenuContent render={render} /> });
    let content = jsx! {
        <Scroller className={styles::submenuScroller} contentClassName={styles::menuScrollerContent} overflow={crate::ScrollOverflow::Auto}
            fade={false} data-flx="ui.action-menu.context-menu.sub-menu.submenu-scroller">
            {content}
        </Scroller>
    };
    jsx! {
        <menu::SubmenuRoot>
            <menu::SubmenuTrigger disabled={disabled} label={label.clone()} {..rest.without(&["data-flx"])}
                className={cx![styles::item, (disabled, styles::disabled), (danger, styles::danger)]}
                data-flx="ui.action-menu.context-menu.sub-menu.trigger">
                <div className={styles::itemLabelContainer} onClick={click} onKeyDown={key_down} role="button" tabIndex={-1}
                    data-flx="ui.action-menu.context-menu.sub-menu.item-label-container">
                    <div className={styles::itemLabelText} data-flx="ui.action-menu.context-menu.sub-menu.item-label-text">{label}</div>
                    {hint.map(|hint| jsx! {
                        <div className={styles::itemHint} data-flx="ui.action-menu.context-menu.sub-menu.item-hint">{hint}</div>
                    })}
                </div>
                <svg className={styles::submenuCaret} width="16" height="16" viewBox="0 0 256 256" aria-hidden="true"
                    data-submenu-caret="true" data-flx="ui.action-menu.context-menu.sub-menu.submenu-caret">
                    <path fill="currentColor" data-flx="ui.action-menu.context-menu.sub-menu.path"
                        d="M184.49 136.49l-80 80a12 12 0 0 1-17-17L159 128L87.51 56.49a12 12 0 1 1 17-17l80 80a12 12 0 0 1-.02 17" />
                </svg>
            </menu::SubmenuTrigger>
            <menu::Portal container={container} data-flx="ui.action-menu.context-menu.sub-menu.portal">
                <menu::Positioner offset={SUBMENU_OFFSET} padding={boundary_padding()}
                    className={styles::contextMenuPositioner} data-flx="ui.action-menu.context-menu.sub-menu.positioner">
                    <menu::Popup aria-label={base::tr!("Submenu")} className={styles::submenuPopover} {..hover_guard()}
                        data-flx="ui.action-menu.context-menu.sub-menu.popup">
                        {SUBMENU_DEPTH.provide(depth + 1, content)}
                    </menu::Popup>
                </menu::Positioner>
            </menu::Portal>
        </menu::SubmenuRoot>
    }
}

#[component]
pub fn MenuSeparator() -> Node {
    jsx! { <menu::Separator className={styles::separator} data-flx="ui.action-menu.context-menu.separator" /> }
}

#[component]
pub fn CheckboxItem(
    #[default(Str::default())] label: Str,
    checked: bool,
    on_checked_change: Callback<bool>,
    disabled: bool,
    children: Node,
    danger: bool,
    close_on_change: bool,
    #[rest] rest: Attrs,
) -> Node {
    let close = use_context_menu_close();
    let change = move |checked: bool| {
        if !disabled {
            on_checked_change.call(checked);
            if close_on_change {
                close.run();
            }
        }
    };
    let text = if label.is_empty() { children.text().into() } else { label.clone() };
    let content = if children.is_empty() { jsx! { <>{label}</> } } else { children };
    jsx! {
        <menu::CheckboxItem checked={checked} onCheckedChange={change} disabled={disabled}
            className={cx![styles::item, styles::checkboxItem, (disabled, styles::disabled), (danger, styles::danger)]}
            label={text} {..rest.without(&["data-flx"])} data-flx="ui.action-menu.context-menu.checkbox-item.item">
            <div className={styles::itemLabel} data-flx="ui.action-menu.context-menu.checkbox-item.item-label">{content}</div>
            <menu::CheckboxItemIndicator className={styles::checkboxIndicator}
                data-flx="ui.action-menu.context-menu.checkbox-item.checkbox-indicator">
                <div className={cx![styles::checkbox, (checked, styles::checkboxChecked)]}
                    data-flx="ui.action-menu.context-menu.checkbox-item.checkbox" />
            </menu::CheckboxItemIndicator>
        </menu::CheckboxItem>
    }
}

/// Loose text has no place in a group; `None` if nothing else is there.
pub(super) fn items_of(children: &Node) -> Option<Node> {
    let all = children.to_vec();
    let count = all.len();
    let items: Vec<Node> = all.into_iter().filter(|child| !matches!(child, Node::Text(_))).collect();
    match items.len() {
        0 => None,
        left if left == count => Some(children.clone()),
        _ => Some(Node::fragment(items)),
    }
}

/// `MenuGroup` of `ContextMenu.tsx`, without the line after it.
#[component]
pub fn MenuGroupPrimitive(children: Node) -> Node {
    jsx! {
        <>
            {items_of(&children).map(|items| jsx! {
                <menu::Group className={styles::group} data-flx="ui.action-menu.context-menu.menu-group.group">{items}</menu::Group>
            })}
        </>
    }
}

#[component]
pub fn MenuGroupLabel(children: Node, class_name: Option<Str>, #[rest] rest: Attrs) -> Node {
    jsx! {
        <menu::GroupLabel data-flx="ui.action-menu.context-menu.menu-group-label.header" {..rest}
            className={cx![styles::groupLabel, class_name]}>
            {children}
        </menu::GroupLabel>
    }
}

/// The menu that is open, once in each window.
#[component]
pub fn ContextMenu(owner_document: Option<web::Document>) -> Node {
    let of_host = use_portal_host().and_then(|host| host.owner_document());
    let document = owner_document.or(of_host).unwrap_or_else(dom::document);
    let open = context_menu().in_document(&document);
    jsx! { <>{open.map(|open| jsx! { <RootContextMenu key={open.id.clone()} open={&open} /> })}</> }
}
