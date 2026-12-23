// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/shared/PermissionComponents.tsx

//! The switches of a role and the allow and deny buttons of a channel rule. A Relay rule has no "inherit".

use base::{tr, Id, Permissions};
use css::PermissionComponents as styles;
use icons::{CheckIcon, Weight, XIcon};
use state::permissions::permission_layout::permission_layout;
use state::permissions::permission_utils::PermissionSpec;
use std::rc::Rc;
use ui::components::form::Switch;
use ui_base::theme::rem_from_px;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PermissionState {
    Allow,
    Deny,
    Neutral,
}

pub fn get_permission_state(permission: Permissions, allow: Permissions, deny: Permissions) -> PermissionState {
    if deny.has(permission) {
        PermissionState::Deny
    } else if allow.has(permission) {
        PermissionState::Allow
    } else {
        PermissionState::Neutral
    }
}

/// What one permission adds: why it cannot be changed, a warning, and something below it.
type Told = Option<Callback<Permissions, Option<Str>>>;

#[component]
pub fn PermissionStateButtons(
    current_state: Option<PermissionState>,
    on_state_change: Callback<PermissionState>,
    disabled: bool,
    #[default(true)] show_active_state: bool,
) -> Node {
    let class_of = |state: PermissionState, active: &'static str| {
        let enabled = if disabled { styles::stateButtonDisabled } else { styles::stateButtonEnabled };
        let is_active = show_active_state && current_state == Some(state);
        cx![styles::stateButton, enabled, if is_active { active } else { styles::stateButtonInactive }]
    };
    let choose = |state| {
        with!((on_state_change) move || if !disabled {
            on_state_change.call(state);
        })
    };
    jsx! {
        <div className={styles::stateButtonsContainer} data-flx="app.permission-components.permission-state-buttons.state-buttons-container">
            <button type="button" className={class_of(PermissionState::Deny, styles::stateButtonDeny)} onClick={choose(PermissionState::Deny)}
                disabled={disabled} aria-label={tr!("Deny")} data-flx="app.permission-components.permission-state-buttons.deny.button">
                <XIcon weight={Weight::Bold} size={rem_from_px(16.0)} data-flx="app.permission-components.permission-state-buttons.x-icon" />
            </button>
            <div className={styles::stateDivider} data-flx="app.permission-components.permission-state-buttons.state-divider--2" />
            <button type="button" className={class_of(PermissionState::Allow, styles::stateButtonAllow)} onClick={choose(PermissionState::Allow)}
                disabled={disabled} aria-label={tr!("Allow")} data-flx="app.permission-components.permission-state-buttons.allow.button">
                <CheckIcon weight={Weight::Bold} size={rem_from_px(16.0)} data-flx="app.permission-components.permission-state-buttons.check-icon" />
            </button>
        </div>
    }
}

#[component]
fn PermissionOverwriteToggle(
    title: Str,
    description: Option<Str>,
    state: PermissionState,
    on_change: Callback<PermissionState>,
    disabled: bool,
    tooltip: Option<Str>,
    extra: Node,
) -> Node {
    let layout = permission_layout();
    let buttons = jsx! { <PermissionStateButtons currentState={state} onStateChange={on_change} disabled={disabled} /> };
    let title_class = if disabled { styles::overwriteToggleTitleDisabled } else { styles::overwriteToggleTitleEnabled };
    jsx! {
        <div className={cx![styles::overwriteToggle, (layout.is_dense(), styles::overwriteToggleDense)]}
            data-flx="app.permission-components.permission-overwrite-toggle.overwrite-toggle">
            <div className={styles::overwriteToggleContent} data-flx="app.permission-components.permission-overwrite-toggle.overwrite-toggle-content">
                <div className={cx![styles::overwriteToggleTitle, title_class]}
                    data-flx="app.permission-components.permission-overwrite-toggle.overwrite-toggle-title">
                    {title}
                </div>
                {description.filter(|text| layout.is_comfy() && !text.is_empty()).map(|description| jsx! {
                    <p className={styles::overwriteToggleDescription}
                        data-flx="app.permission-components.permission-overwrite-toggle.overwrite-toggle-description">
                        {description}
                    </p>
                })}
                {extra}
            </div>
            <div className={styles::overwriteToggleActions} data-flx="app.permission-components.permission-overwrite-toggle.overwrite-toggle-actions">
                {match tooltip {
                    Some(tooltip) => jsx! {
                        <Tooltip text={tooltip}>
                            <div className={styles::tooltipTriggerInline}
                                data-flx="app.permission-components.permission-overwrite-toggle.tooltip-trigger-inline">
                                {buttons}
                            </div>
                        </Tooltip>
                    },
                    None => buttons,
                }}
            </div>
        </div>
    }
}

/// Why it cannot be changed, and the text for its tooltip.
fn limits(flag: Permissions, disabled: bool, reason: &Told, warning: &Told) -> (bool, Option<Str>) {
    let reason = reason.as_ref().and_then(|reason| reason.call(flag));
    let is_disabled = disabled || reason.is_some();
    let warning = warning.as_ref().and_then(|warning| warning.call(flag));
    (is_disabled, reason.filter(|text| !text.is_empty()).or(warning).filter(|text| !text.is_empty()))
}

#[component]
pub fn PermissionOverwriteCategory(
    spec: PermissionSpec,
    allow: Permissions,
    deny: Permissions,
    on_permission_change: Callback<(Permissions, PermissionState)>,
    disabled: bool,
    get_permission_disabled_reason: Told,
    get_permission_warning: Told,
    get_permission_extra: Option<Callback<(Permissions, PermissionState), Node>>,
    is_first: bool,
) -> Node {
    let layout = permission_layout();
    let toggles: Vec<Node> = spec.permissions.iter().map(|entry| {
        let flag = entry.flag;
        let state = get_permission_state(flag, allow, deny);
        let (disabled, tooltip) = limits(flag, disabled, &get_permission_disabled_reason, &get_permission_warning);
        let on_change = with!((on_permission_change) move |state| on_permission_change.call((flag, state)));
        let extra = get_permission_extra.as_ref().map_or(Node::Empty, |extra| extra.call((flag, state)));
        jsx! {
            <PermissionOverwriteToggle key={flag.0} title={&entry.title} description={entry.description.clone()} state={state}
                onChange={on_change} disabled={disabled} tooltip={tooltip} extra={extra} />
        }
    }).collect();
    jsx! {
        <div className={styles::categoryContainer} data-flx="app.permission-components.permission-overwrite-category.category-container">
            {(!is_first).then(|| jsx! {
                <div className={styles::categoryDivider} data-flx="app.permission-components.permission-overwrite-category.category-divider" />
            })}
            <h3 className={styles::categoryTitle} data-flx="app.permission-components.permission-overwrite-category.category-title">{spec.title}</h3>
            <div className={cx![styles::categoryPermissions, (layout.is_dense(), styles::categoryPermissionsDense), (layout.is_grid(), styles::categoryPermissionsGrid)]}
                data-flx="app.permission-components.permission-overwrite-category.category-permissions">
                {toggles}
            </div>
        </div>
    }
}

#[component]
fn PermissionRoleToggle(
    title: Str,
    description: Option<Str>,
    enabled: bool,
    on_toggle: Callback,
    disabled: bool,
    tooltip: Option<Str>,
    extra: Node,
) -> Node {
    let layout = permission_layout();
    let switch = jsx! {
        <Switch label={title} description={description.filter(|_| layout.is_comfy()).unwrap_or_default()} value={enabled} onChange={move |_| on_toggle.run()}
            disabled={disabled} compact={layout.is_dense()} data-flx="app.permission-components.permission-role-toggle.ui-switch.toggle" />
    };
    jsx! {
        <div className={cx![styles::roleToggle, (layout.is_dense(), styles::roleToggleDense)]}
            data-flx="app.permission-components.permission-role-toggle.role-toggle">
            {match tooltip {
                Some(tooltip) => jsx! {
                    <Tooltip text={tooltip}>
                        <div className={styles::tooltipTriggerBlock} data-flx="app.permission-components.permission-role-toggle.tooltip-trigger-block">
                            {switch}
                        </div>
                    </Tooltip>
                },
                None => switch,
            }}
            {extra}
        </div>
    }
}

#[component]
pub fn PermissionRoleCategory(
    spec: PermissionSpec,
    role_permissions: Permissions,
    on_permission_toggle: Callback<Permissions>,
    disabled: bool,
    get_permission_disabled_reason: Told,
    get_permission_warning: Told,
    get_permission_extra: Option<Callback<(Permissions, bool), Node>>,
    is_first: bool,
) -> Node {
    let layout = permission_layout();
    let toggles: Vec<Node> = spec.permissions.iter().map(|entry| {
        let flag = entry.flag;
        let enabled = role_permissions.has(flag);
        let (disabled, tooltip) = limits(flag, disabled, &get_permission_disabled_reason, &get_permission_warning);
        let on_toggle = with!((on_permission_toggle) move || on_permission_toggle.call(flag));
        let extra = get_permission_extra.as_ref().map_or(Node::Empty, |extra| extra.call((flag, enabled)));
        jsx! {
            <PermissionRoleToggle key={flag.0} title={&entry.title} description={entry.description.clone()} enabled={enabled}
                onToggle={on_toggle} disabled={disabled} tooltip={tooltip} extra={extra} />
        }
    }).collect();
    jsx! {
        <div className={styles::roleCategoryContainer} data-flx="app.permission-components.permission-role-category.role-category-container">
            {(!is_first).then(|| jsx! {
                <div className={styles::roleCategoryDivider} data-flx="app.permission-components.permission-role-category.role-category-divider" />
            })}
            <h3 className={styles::roleCategoryTitle} data-flx="app.permission-components.permission-role-category.role-category-title">{spec.title}</h3>
            <div className={cx![styles::roleCategoryPermissions, (layout.is_dense(), styles::roleCategoryPermissionsDense), (layout.is_grid(), styles::roleCategoryPermissionsGrid)]}
                data-flx="app.permission-components.permission-role-category.role-category-permissions">
                {toggles}
            </div>
        </div>
    }
}

pub const DEFAULT_ROLE_COLOR_HEX: &str = "#99aab5";

pub fn get_role_color(color: u32) -> String {
    format!("#{color:06x}")
}

pub fn get_role_swatch_color(color: u32) -> String {
    if color == 0 { DEFAULT_ROLE_COLOR_HEX.into() } else { get_role_color(color) }
}

/// The highest first; `of` gives the number and position of one.
pub fn sort_roles_by_position<T>(roles: &mut [Rc<T>], of: impl Fn(&T) -> (Id, i64)) {
    roles.sort_by(|a, b| {
        let ((a_id, a_position), (b_id, b_position)) = (of(a), of(b));
        b_position.cmp(&a_position).then(a_id.cmp(&b_id))
    });
}
