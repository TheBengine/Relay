// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/shared/SettingsModalLayout.tsx

//! The parts of a settings window: the menu on the left, the page on the right.

use super::settings_modal_layout_utils::{handle_settings_tree_key_down, sync_sidebar_tab_stops, SettingsTreeApi};
use base::tr;
use css::{DirectionalIcons, NotificationDot, SettingsModalLayout as styles};
use icons::{CaretRightIcon, Icon, IconRef, Weight};
use ui_base::accessibility::accessibility;
use ui_base::focus_ring::FocusRing;
use ui_base::scroller::{use_scroller, Scroller};
use ui_base::theme::rem_from_px;
use view::prelude::*;
use web::{ScrollIntoViewOptions, ScrollLogicalPosition};

static SETTINGS_TREE: Context<SettingsTreeApi> = Context::new(SettingsTreeApi::default);

/// `<SettingsTreeProvider value={tree}>`
pub fn provide_settings_tree(tree: SettingsTreeApi, children: Node) -> Node {
    SETTINGS_TREE.provide(tree, children)
}

#[component]
pub fn SettingsModalContainer(children: Node, fullscreen: bool) -> Node {
    jsx! {
        <div className={cx![styles::container, (fullscreen, styles::containerFullscreen)]}
            data-flx="app.settings-modal-layout.settings-modal-container.container">
            {children}
        </div>
    }
}

#[component]
pub fn SettingsModalDesktopSidebar(children: Node) -> Node {
    jsx! {
        <div className={styles::desktopSidebar} data-flx="app.settings-modal-layout.settings-modal-desktop-sidebar.desktop-sidebar">
            <div className={styles::desktopSidebarInner} data-flx="app.settings-modal-layout.settings-modal-desktop-sidebar.desktop-sidebar-inner">
                {children}
            </div>
        </div>
    }
}

/// `ref={}` is what takes the focus when a tab is opened with a key.
#[component]
pub fn SettingsModalDesktopContent(children: Node, tabpanel_id: Option<Str>, labelled_by: Option<Str>, #[rest] rest: Attrs) -> Node {
    jsx! {
        <div className={styles::desktopContent} role="region" id={tabpanel_id} aria-labelledby={labelled_by} tabIndex={-1} {..rest}
            data-flx="app.settings-modal-layout.settings-modal-desktop-content-component.desktop-content">
            <div className={styles::desktopContentPad}
                data-flx="app.settings-modal-layout.settings-modal-desktop-content-component.desktop-content-pad">
                <div className={styles::desktopContentCard}
                    data-flx="app.settings-modal-layout.settings-modal-desktop-content-component.desktop-content-card">
                    {children}
                </div>
            </div>
        </div>
    }
}

/// `scroll_key`: another page begins at its top. `scroller` is told the element that scrolls.
#[component]
pub fn SettingsModalDesktopScroll(children: Node, scroll_key: Option<Str>, scroller: Option<State<Option<HtmlElement>>>) -> Node {
    let handle = use_scroller();
    use_effect(Always, move || {
        if let Some(scroller) = scroller {
            scroller.set(handle.viewport());
        }
    });
    let key = scroll_key.unwrap_or_else(|| "settings-modal-desktop-scroll".into());
    jsx! {
        <Scroller handle={handle} className={styles::desktopScroll} key={key} data-settings-scroll-container="true"
            data-flx="app.settings-modal-layout.settings-modal-desktop-scroll.desktop-scroll">
            <div className={styles::desktopScrollSpacerTop}
                data-flx="app.settings-modal-layout.settings-modal-desktop-scroll.desktop-scroll-spacer-top" />
            <div className={styles::desktopScrollInner} data-flx="app.settings-modal-layout.settings-modal-desktop-scroll.desktop-scroll-inner">
                {children}
            </div>
            <div className={styles::desktopScrollSpacerBottom}
                data-flx="app.settings-modal-layout.settings-modal-desktop-scroll.desktop-scroll-spacer-bottom" />
        </Scroller>
    }
}

#[component]
pub fn SettingsModalSidebarNav(children: Node, header: Node, footer: Node) -> Node {
    let tree = use_context(&SETTINGS_TREE);
    let sidebar_list = use_ref(|| None::<HtmlElement>);
    let instructions_id = use_id();
    use_layout_effect(Always, move || sync_sidebar_tab_stops(sidebar_list.get().as_ref(), None));
    jsx! {
        <>
            {(!header.is_empty()).then(|| jsx! {
                <div className={styles::sidebarHeader} data-flx="app.settings-modal-layout.settings-modal-sidebar-nav.sidebar-header">{header}</div>
            })}
            <nav aria-label={tr!("Settings sections")} className={styles::sidebarNavWrapper}
                data-flx="app.settings-modal-layout.settings-modal-sidebar-nav.sidebar-nav-wrapper">
                <Scroller className={styles::sidebarNav} key="settings-modal-sidebar-nav"
                    data-flx="app.settings-modal-layout.settings-modal-sidebar-nav.sidebar-nav">
                    <div className={styles::sidebarNavContent} data-flx="app.settings-modal-layout.settings-modal-sidebar-nav.sidebar-nav-content">
                        <p id={instructions_id.clone()} className={styles::srOnly}
                            data-flx="app.settings-modal-layout.settings-modal-sidebar-nav.sidebar-nav-instructions">
                            {tr!("Use the Up and Down arrow keys to move between items and Space or Enter to open one. Where a tab has sections, the Right arrow expands it and the Left arrow collapses it.")}
                        </p>
                        <div ref={sidebar_list} className={styles::sidebarNavList} data-settings-sidebar-list="true" role="tree"
                            aria-orientation="vertical" aria-label={tr!("Settings sections")} aria-describedby={instructions_id}
                            onKeyDownCapture={move |e: KeyboardEvent| {
                                handle_settings_tree_key_down(&e, tree);
                            }}
                            data-flx="app.settings-modal-layout.settings-modal-sidebar-nav.sidebar-nav-list.sidebar-nav-key-down">
                            {children}
                        </div>
                        {(!footer.is_empty()).then(|| jsx! {
                            <div className={styles::sidebarNavFooter}
                                data-flx="app.settings-modal-layout.settings-modal-sidebar-nav.sidebar-nav-footer">
                                {footer}
                            </div>
                        })}
                    </div>
                </Scroller>
            </nav>
        </>
    }
}

/// With its `SettingsModalSidebarCategoryTitle`, if `title` is given.
#[component]
pub fn SettingsModalSidebarCategory(title: Node, children: Node) -> Node {
    let title_id = use_id();
    let has_title = !title.is_empty();
    jsx! {
        <section className={styles::sidebarCategory} role="group" aria-labelledby={has_title.then(|| title_id.clone())}
            data-flx="app.settings-modal-layout.settings-modal-sidebar-category.sidebar-category">
            {has_title.then(|| jsx! {
                <h2 id={title_id} role="none" className={styles::sidebarCategoryTitle}
                    data-flx="app.settings-modal-layout.settings-modal-sidebar-category-title.sidebar-category-title">
                    {title}
                </h2>
            })}
            {children}
        </section>
    }
}

/// `id` and `controls_id` together make it a tab; `expandable_id` one with parts, which stand in `sections_group_id`.
#[component]
pub fn SettingsModalSidebarItem(
    label: Node,
    icon: IconRef,
    #[default(Weight::Fill)] icon_weight: Weight,
    selected: bool,
    danger: bool,
    #[default(true)] auto_select_on_keyboard_navigation: bool,
    on_click: Option<Callback>,
    on_request_content_focus: Option<Callback>,
    id: Option<Str>,
    controls_id: Option<Str>,
    expandable_id: Option<Str>,
    sections_group_id: Option<Str>,
    #[default(true)] toggle_on_selected_click: bool,
    attention_label: Option<Str>,
) -> Node {
    let button = use_ref(|| None::<HtmlElement>);
    let focus_content_after_activation = use_ref(|| false);
    let tree = use_context(&SETTINGS_TREE);
    use_effect(selected, move || {
        if let Some(button) = button.get().filter(|_| selected) {
            let nearest = ScrollIntoViewOptions::new();
            nearest.set_block(ScrollLogicalPosition::Nearest);
            button.scroll_into_view_with_scroll_into_view_options(&nearest);
        }
    });
    let is_tab = id.is_some() && controls_id.is_some();
    let expandable_id = expandable_id.filter(|_| is_tab);
    let expandable = expandable_id.is_some();
    let expanded = expandable_id.as_ref().is_some_and(|id| tree.is_expanded(id));
    let handle_click = with!((expandable_id) move || {
        let should_focus_content = focus_content_after_activation.replace(false);
        if let Some(button) = button.get() {
            let _ = button.focus();
        }
        if let Some(id) = expandable_id.as_ref().filter(|_| selected && toggle_on_selected_click) {
            tree.toggle(id);
            return;
        }
        if let Some(on_click) = &on_click {
            on_click.run();
        }
        if let Some(focus) = on_request_content_focus.clone().filter(|_| should_focus_content) {
            view::set_timeout(0, move || focus.run());
        }
    });
    let handle_key_down = move |e: KeyboardEvent| {
        if matches!(e.key().as_str(), "Enter" | " " | "Spacebar") && !(expandable && selected) {
            focus_content_after_activation.set(true);
        }
    };
    let mut attrs = Attrs::new();
    if is_tab {
        attrs = attrs
            .set("data-settings-tab", "true")
            .set("data-selected", selected.then_some("true"))
            .set("data-auto-select-on-keyboard-navigation", (!auto_select_on_keyboard_navigation).then_some("false"))
            .set("data-expandable", expandable.then_some("true"))
            .set("data-tab-id", expandable_id)
            .set("aria-selected", if selected { "true" } else { "false" })
            .set("aria-expanded", expandable.then_some(if expanded { "true" } else { "false" }))
            .set("aria-owns", sections_group_id.filter(|_| expandable && expanded))
            .set("aria-keyshortcuts", expandable.then_some("ArrowRight ArrowLeft"));
    }
    let data_flx = match is_tab {
        true => "app.settings-modal-layout.settings-modal-sidebar-item.button",
        false => "app.settings-modal-layout.settings-modal-sidebar-item.button--2",
    };
    jsx! {
        <FocusRing offset={-2.0} focusClassName={styles::sidebarItemFocused}>
            <button data-flx={data_flx} ref={button} id={id} type="button"
                className={cx![styles::sidebarItem, (selected, styles::sidebarItemSelected), (danger, styles::sidebarItemDanger)]}
                onClick={handle_click} onKeyDown={handle_key_down} onBlur={move || focus_content_after_activation.set(false)}
                tabIndex={if selected { 0 } else { -1 }} data-settings-sidebar-item="true"
                data-reduced-motion={accessibility().use_reduced_motion().then_some("true")}
                role="treeitem" aria-level={1} aria-controls={controls_id} {..attrs}>
                <Icon icon={icon} className={styles::sidebarItemIcon} size={rem_from_px(20.0)} weight={icon_weight}
                    data-flx="app.settings-modal-layout.settings-modal-sidebar-item.sidebar-item-icon" />
                <span className={styles::sidebarItemLabel} data-flx="app.settings-modal-layout.settings-modal-sidebar-item.sidebar-item-label">
                    {label}
                </span>
                {(expandable || attention_label.is_some()).then(|| jsx! {
                    <span className={styles::sidebarItemTrailing}
                        data-flx="app.settings-modal-layout.settings-modal-sidebar-item.sidebar-item-trailing">
                        {attention_label.map(|label| jsx! {
                            <>
                                <span className={cx![NotificationDot::dot, styles::sidebarItemAttentionDot]} aria-hidden="true"
                                    data-flx="app.settings-modal-layout.settings-modal-sidebar-item.attention-dot" />
                                <span className={NotificationDot::srOnly} data-flx="ui.notification-dot.label">{label}</span>
                            </>
                        })}
                        {expandable.then(|| jsx! {
                            <CaretRightIcon className={cx![DirectionalIcons::mirrored, styles::sidebarItemChevron]} size={rem_from_px(16.0)}
                                weight={Weight::Bold} aria-hidden="true"
                                data-flx="app.settings-modal-layout.settings-modal-sidebar-item.sidebar-item-chevron" />
                        })}
                    </span>
                })}
            </button>
        </FocusRing>
    }
}

#[component]
pub fn SettingsModalSidebarFooter(children: Node) -> Node {
    jsx! {
        <div className={styles::sidebarFooter} data-flx="app.settings-modal-layout.settings-modal-sidebar-footer.sidebar-footer">{children}</div>
    }
}

#[component]
pub fn SettingsModalSidebarSubItem(label: Node, section_id: Str, is_active: bool, on_click: Callback) -> Node {
    jsx! {
        <FocusRing offset={-2.0}>
            <button type="button" className={cx![styles::sidebarSubItem, (is_active, styles::sidebarSubItemActive)]}
                onClick={move || on_click.run()} role="treeitem" aria-level={2} aria-selected={is_active} tabIndex={-1}
                data-settings-sidebar-item="true" data-section-id={section_id}
                data-flx="app.settings-modal-layout.settings-modal-sidebar-sub-item.sidebar-sub-item.click.button">
                <span className={styles::sidebarSubItemIndicator}
                    data-flx="app.settings-modal-layout.settings-modal-sidebar-sub-item.sidebar-sub-item-indicator" />
                <span className={styles::sidebarSubItemLabel} data-flx="app.settings-modal-layout.settings-modal-sidebar-sub-item.sidebar-sub-item-label">
                    {label}
                </span>
            </button>
        </FocusRing>
    }
}

/// `active_index`: the item whose `is_active` is set; the bar beside the items glides to it.
#[component]
pub fn SettingsModalSidebarSubItems(
    children: Node,
    expanded: bool,
    group_id: Str,
    labelled_by: Option<Str>,
    active_index: Option<usize>,
) -> Node {
    let container = use_ref(|| None::<HtmlElement>);
    let still = accessibility().use_reduced_motion();
    use_effect((active_index, expanded, children.clone()), move || {
        let (Some(index), Some(container), true) = (active_index, container.get(), expanded) else { return };
        let Some(active) = container.children().item(index as u32) else { return };
        let (around, place) = (container.get_bounding_client_rect(), active.get_bounding_client_rect());
        let _ = container.style().set_property("--active-top", &format!("{}px", place.top() - around.top()));
        let _ = container.style().set_property("--active-height", &format!("{}px", place.height()));
    });
    let has_active = active_index.is_some();
    jsx! {
        <div className={styles::sidebarSubItemsWrap} data-expanded={if expanded { "true" } else { "false" }}
            data-reduced-motion={if still { "true" } else { "false" }}
            data-flx="app.settings-modal-layout.settings-modal-sidebar-sub-items.sidebar-sub-items-wrap">
            <div ref={container} id={group_id} role="group" aria-labelledby={labelled_by} aria-hidden={!expanded} inert={!expanded}
                className={styles::sidebarSubItems} data-has-active={if has_active && expanded { "true" } else { "false" }}
                data-reduced-motion={if still { "true" } else { "false" }}
                style={has_active.then(|| style! { "--active-top" => "0px", "--active-height" => "0px" })}
                data-flx="app.settings-modal-layout.settings-modal-sidebar-sub-items.sidebar-sub-items">
                {children}
            </div>
        </div>
    }
}
