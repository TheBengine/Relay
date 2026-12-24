// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/components/QuickCssWorkspace.tsx

//! All that is in the panel or the window: the header with the tabs, and what the chosen tab shows.

use super::discard::request_quick_css_editor_close;
use super::files::QuickCssFiles;
use super::panel::{keyboard_delta, PanelControls, PANEL_CONTROLS};
use super::panel_layout::{panel_layout, PanelMode};
use super::reference::QuickCssReference;
use crate::themes::commands::{
    close_quick_css_editor, move_quick_css_editor, set_quick_css_editor_focus_handle, toggle_custom_css, toggle_quick_css_editor_focus, FocusHandle,
};
use crate::themes::settings_state::{theme_settings, EditorTab, FocusTarget, Placement};
use crate::themes::{AssetsSection, BaseThemeSection, ColorsAndFontsSection, YourThemesSection, IN_EDITOR};
use base::{texts, tr};
use css::QuickCssWorkspace as styles;
use icons::{ArrowSquareInIcon, ArrowSquareOutIcon, DotsSixVerticalIcon, PictureInPictureIcon, SidebarSimpleIcon, XIcon};
use state::input::input_keybind::{input_keybind, platform};
use state::input::keybind_commands::KeybindCommand;
use state::keybindings::keybind_event_utils::{matches_combo, KeyPress};
use ui::tabs::{tab_element_id, tab_panel_element_id, TabItem, Tabs};
use ui_base::focus_ring::FocusRingScope;
use ui_base::theme::{rem_from_px, theme_library};
use ui_base::tooltip::{Tooltip, TooltipPosition};
use view::prelude::*;
use view::web::Element;

const TABS: [(EditorTab, &str); 5] = [
    (EditorTab::Css, "css"),
    (EditorTab::Colors, "colors"),
    (EditorTab::Themes, "themes"),
    (EditorTab::Assets, "assets"),
    (EditorTab::Reference, "reference"),
];
fn tab_key(tab: EditorTab) -> &'static str {
    TABS.iter().find(|(known, _)| *known == tab).map_or("css", |(_, key)| key)
}
fn tab_label(tab: EditorTab) -> Str {
    match tab {
        EditorTab::Css => tr!("CSS"),
        EditorTab::Colors => tr!("Colours and fonts"),
        EditorTab::Themes => tr!("Themes"),
        EditorTab::Assets => tr!("Assets"),
        EditorTab::Reference => tr!("Reference"),
    }
}
fn focus_key(target: FocusTarget) -> Option<&'static str> {
    match target {
        FocusTarget::Float => Some("float"),
        FocusTarget::DockLeft => Some("dock-left"),
        FocusTarget::DockRight => Some("dock-right"),
        FocusTarget::Editor | FocusTarget::Tab => None,
    }
}

fn header_button(label: Str, icon: Node, focus: Option<FocusTarget>, click: impl Fn() + 'static) -> Node {
    jsx! {
        <Tooltip key={&label} text={&label} position={TooltipPosition::Bottom}>
            <button type="button" className={styles::headerButton} aria-label={&label} onClick={click} data-focus-key={focus.and_then(focus_key)}
                data-flx="theme-settings.quick-css-workspace.header-button.button">{icon}</button>
        </Tooltip>
    }
}
macro_rules! header_icon {
    ($icon:ident) => { header_icon!($icon, None::<Str>) };
    ($icon:ident, $class:expr) => {
        jsx! {
            <$icon size={rem_from_px(18.0)} weight="bold" className={$class} data-flx="theme-settings.quick-css-workspace.header-button.icon" />
        }
    };
}

fn panel_buttons(panel: &PanelControls) -> Vec<Node> {
    let set_mode = |mode: PanelMode| move || {
        panel_layout().set_mode(mode);
        let next = if mode == PanelMode::Floating { FocusTarget::DockRight } else { FocusTarget::Float };
        theme_settings().pending_focus.set(Some(next));
    };
    let mut buttons = Vec::new();
    if panel.can_dock && panel.mode != PanelMode::DockLeft {
        let click = set_mode(PanelMode::DockLeft);
        buttons.push(header_button(tr!("Dock to the left"), header_icon!(SidebarSimpleIcon), Some(FocusTarget::DockLeft), click));
    }
    if panel.can_dock && panel.mode != PanelMode::DockRight {
        let click = set_mode(PanelMode::DockRight);
        let icon = header_icon!(SidebarSimpleIcon, styles::mirroredIcon);
        buttons.push(header_button(tr!("Dock to the right"), icon, Some(FocusTarget::DockRight), click));
    }
    if panel.mode != PanelMode::Floating {
        let click = set_mode(PanelMode::Floating);
        buttons.push(header_button(tr!("Float"), header_icon!(PictureInPictureIcon), Some(FocusTarget::Float), click));
    }
    let pop_out = || move_quick_css_editor(Placement::Window);
    buttons.push(header_button(tr!("Open in a new window"), header_icon!(ArrowSquareOutIcon), None, pop_out));
    let close = || request_quick_css_editor_close(|| close_quick_css_editor(None));
    buttons.push(header_button(texts::CLOSE.into(), header_icon!(XIcon), None, close));
    buttons
}

#[component]
fn WorkspaceHeader(id_prefix: Str) -> Node {
    let panel = use_context(&PANEL_CONTROLS);
    let floating = panel.clone().filter(|panel| panel.mode == PanelMode::Floating);
    let tabs = TABS.iter().map(|(tab, key)| TabItem { key: (*key).into(), label: tab_label(*tab).into_node() }).collect::<Vec<_>>();
    let choose = |key: Str| {
        if let Some((tab, _)) = TABS.iter().find(|(_, known)| **known == *key) {
            theme_settings().tab.set(*tab);
        }
    };
    let header_down = with!((floating) move |event: PointerEvent| {
        let on = event.target().map(|target| target.unchecked_into::<Element>());
        let on_control = on.is_some_and(|on| on.closest("button, [role=\"tab\"], input, a").ok().flatten().is_some());
        if let Some(panel) = floating.as_ref().filter(|_| !on_control) {
            panel.start_move.call(event);
        }
    });
    let grip = floating.clone().map(|panel| {
        let start = panel.start_move.clone();
        let key_down = move |event: KeyboardEvent| {
            if let Some(delta) = keyboard_delta(&event) {
                event.prevent_default();
                panel.move_by.call(delta);
            }
        };
        jsx! {
            <button type="button" className={styles::grip} aria-label={tr!("Move the editor. Use the arrow keys to move it.")}
                onPointerDown={move |event: PointerEvent| start.call(event)} onKeyDown={key_down}
                data-flx="theme-settings.quick-css-workspace.grip">
                <DotsSixVerticalIcon size={rem_from_px(18.0)} weight="bold" data-flx="theme-settings.quick-css-workspace.dots-six-vertical-icon" />
            </button>
        }
    });
    let buttons = match &panel {
        Some(panel) => panel_buttons(panel),
        None => {
            let back = || move_quick_css_editor(Placement::Panel);
            vec![header_button(tr!("Move back into Relay"), header_icon!(ArrowSquareInIcon), None, back)]
        }
    };
    jsx! {
        <div className={cx![styles::header, floating.is_some().then_some(styles::headerDraggable)]} onPointerDown={header_down}
            data-flx="theme-settings.quick-css-workspace.header">
            {grip}
            <div className={styles::tabs} data-flx="theme-settings.quick-css-workspace.tabs">
                <Tabs tabs={tabs} activeTab={tab_key(theme_settings().tab.get())} onTabChange={choose} idPrefix={id_prefix}
                    className={styles::tabList} />
            </div>
            <div className={styles::headerActions} data-flx="theme-settings.quick-css-workspace.header-actions">{buttons}</div>
        </div>
    }
}

fn settings_tab(id_prefix: &str, tab: EditorTab) -> Node {
    let content = match tab {
        EditorTab::Css => return Node::Empty,
        EditorTab::Colors => jsx! { <><BaseThemeSection /><ColorsAndFontsSection /></> },
        EditorTab::Themes => jsx! { <YourThemesSection /> },
        EditorTab::Assets => jsx! { <AssetsSection /> },
        EditorTab::Reference => jsx! { <QuickCssReference /> },
    };
    let key = tab_key(tab);
    let content = jsx! {
        <div className={styles::settingsContent} data-flx="theme-settings.quick-css-workspace.settings-content">{content}</div>
    };
    jsx! {
        <div key={key} role="tabpanel" id={tab_panel_element_id(id_prefix, key)} aria-labelledby={tab_element_id(id_prefix, key)}
            className={styles::settingsBody} data-flx="theme-settings.quick-css-workspace.settings-body">{IN_EDITOR.provide(true, content)}</div>
    }
}

fn find(root: &HtmlElement, selector: &str) -> Option<HtmlElement> {
    root.query_selector(selector).ok().flatten().map(|element| element.unchecked_into())
}
const SELECTED_TAB: &str = "[role=\"tab\"][aria-selected=\"true\"]";

/// The two shortcuts that work in the whole window also work in the editor's own page.
fn shortcut(event: web::KeyboardEvent) {
    let press = KeyPress::from(&event);
    let is = |command: KeybindCommand| {
        untracked(|| input_keybind().get_active_combos_for_action(command)).iter().any(|combo| matches_combo(combo, &press, platform().mac))
    };
    let act = if is(KeybindCommand::SystemOpenThemeStudioPopout) {
        toggle_quick_css_editor_focus
    } else if is(KeybindCommand::SystemToggleCustomCss) {
        toggle_custom_css
    } else {
        return;
    };
    event.prevent_default();
    event.stop_propagation();
    act();
}

#[component]
pub fn QuickCssWorkspace() -> Node {
    let id_prefix = use_id();
    let root_ref = use_ref(|| None::<HtmlElement>);
    let tab = theme_settings().tab.get();
    let pending = theme_settings().pending_focus.get().filter(|target| *target != FocusTarget::Editor);
    use_effect((), || view::spawn(theme_library().init()));
    use_effect(pending, move || {
        let target = pending?;
        Some(Frame::next(move |_| {
            let Some(root) = root_ref.get() else { return };
            let named = focus_key(target).and_then(|key| find(&root, &format!("[data-focus-key=\"{key}\"]")));
            if let Some(element) = named.or_else(|| find(&root, SELECTED_TAB)) {
                let _ = element.focus();
            }
            theme_settings().pending_focus.set(None);
        }))
    });
    use_effect((), move || {
        let root = root_ref.get()?;
        let document = root.owner_document()?;
        let has_focus = with!((root, document) move || {
            document.has_focus().unwrap_or(false) && root.contains(document.active_element().as_ref().map(|active| active.unchecked_ref()))
        });
        let focus = move || {
            let editor = find(&root, "[role=\"tabpanel\"]:not([hidden]) .cm-content");
            if let Some(element) = editor.or_else(|| find(&root, SELECTED_TAB)) {
                let _ = element.focus();
            }
        };
        set_quick_css_editor_focus_handle(Some(FocusHandle { focus: Box::new(focus), has_focus: Box::new(has_focus) }));
        let keys = Listener::with(&document, "keydown", Listen::CAPTURE, shortcut);
        Some(move || {
            // Closing with the shortcut runs this from inside the listener.
            view::queue_microtask(move || drop(keys));
            set_quick_css_editor_focus_handle(None);
        })
    });
    jsx! {
        <div ref={root_ref} role="region" aria-label={tr!("Quick CSS editor")} className={styles::root} data-flx="theme-settings.quick-css-workspace.root">
            <FocusRingScope containerRef={root_ref}>
                <WorkspaceHeader idPrefix={&id_prefix} />
                <div role="tabpanel" id={tab_panel_element_id(&id_prefix, "css")} aria-labelledby={tab_element_id(&id_prefix, "css")}
                    hidden={tab != EditorTab::Css} className={styles::cssPanel} data-flx="theme-settings.quick-css-workspace.css-panel">
                    <QuickCssFiles />
                </div>
                {settings_tab(&id_prefix, tab)}
            </FocusRingScope>
        </div>
    }
}
