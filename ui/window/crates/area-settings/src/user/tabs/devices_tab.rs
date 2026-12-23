// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/DevicesTab.tsx

use super::said;
use super::selectable_settings_list::{use_selectable_settings_list, SelectableSettingsList, SelectionCheckbox};
use crate::user::device_revoke_modal::DeviceRevokeModal;
use base::{texts, tr};
use css::DevicesTab as styles;
use icons::{DeviceMobileIcon, InfoIcon, MonitorIcon, WifiSlashIcon, Weight, XIcon};
use markdown::text::dates::{format_timestamp, TimestampStyle};
use state::auth::auth_session::{AuthSession, FetchStatus};
use state::auth::auth_session_commands;
use state::auth_sessions;
use state::user::user_message_descriptors::{clear_selection_descriptor, revoke_device_descriptor, unknown_device_descriptor};
use std::rc::Rc;
use ui::commands::modal_commands::{self, modal};
use ui::components::spinner::Spinner;
use ui::dialogs::shared::{SettingsTabContainer, SettingsTabContent, SettingsTabSection, StatusAction, StatusSlate};
use ui::dialogs::{modal, ModalSize};
use ui::utils::keyboard_utils::is_keyboard_activation_key;
use ui::utils::use_element_overflow::{use_element_overflow, OverflowAxis};
use ui::{Button, ButtonVariant, Tooltip, TooltipMaxWidth};
use view::prelude::*;

fn load() {
    // The store says when it went wrong.
    view::spawn(async { let _ = auth_session_commands::fetch().await; });
}

fn last_used(session: &AuthSession) -> Str {
    match session.approx_last_used_at {
        Some(at) => format_timestamp((at.ms() / 1000.0).max(0.0) as u64, TimestampStyle::RelativeTime).into(),
        None => texts::UNKNOWN.into(),
    }
}

fn ask_to_sign_out(session_id_hashes: Vec<Str>) {
    if !session_id_hashes.is_empty() {
        modal_commands::push(modal(move || jsx! { <DeviceRevokeModal sessionIdHashes={session_id_hashes.clone()} /> }));
    }
}

#[component]
fn DeviceMetadataLine(value: Str) -> Node {
    let element = use_state(|| None::<web::Element>);
    let element_ref = use_callback((), move |node: Option<web::Element>| element.set(node));
    let is_overflowing = use_element_overflow(element.get(), OverflowAxis::Horizontal);
    jsx! {
        <Tooltip text={if is_overflowing { value.clone() } else { Str::EMPTY }} maxWidth={TooltipMaxWidth::Xl}>
            <span ref={element_ref} className={styles::metadataLine} data-flx="user.devices-tab.auth-session-item.metadata-line">{value}</span>
        </Tooltip>
    }
}

#[component]
fn DeviceDetailRow(name: &'static str, label: &'static str, children: Node) -> Node {
    let flx = format!("user.devices-tab.device-details-modal.{name}");
    jsx! {
        <div className={styles::deviceDetailRow} data-flx={flx.clone()}>
            <div className={styles::deviceDetailLabel} data-flx={format!("{flx}.label")}>{said(label)}</div>
            <div className={styles::deviceDetailValue} data-flx={format!("{flx}.value")}>{children}</div>
        </div>
    }
}

#[component]
fn DeviceDetailsModal(session: Rc<AuthSession>) -> Node {
    jsx! {
        <modal::Root size={ModalSize::Small} centered data-flx="user.devices-tab.device-details-modal.modal-root">
            <modal::Header title={said("Device details")} data-flx="user.devices-tab.device-details-modal.header" />
            <modal::Content data-flx="user.devices-tab.device-details-modal.content">
                <modal::ContentLayout data-flx="user.devices-tab.device-details-modal.content-layout">
                    <div className={styles::deviceDetailList} data-flx="user.devices-tab.device-details-modal.detail-list">
                        <DeviceDetailRow name="device" label="Device">{session.client_os().unwrap_or_else(unknown_device_descriptor)}</DeviceDetailRow>
                        <DeviceDetailRow name="client" label="Client">{session.client_platform().unwrap_or(texts::UNKNOWN.into())}</DeviceDetailRow>
                        {session.client_location().map(|location| jsx! {
                            <DeviceDetailRow name="location" label="Location">{location}</DeviceDetailRow>
                        })}
                        {session.masked_ip.clone().filter(|ip| !ip.is_empty()).map(|ip| jsx! {
                            <DeviceDetailRow name="ip" label="IP address">
                                <span className={styles::deviceDetailMono} data-flx="user.devices-tab.device-details-modal.ip-text">{ip}</span>
                            </DeviceDetailRow>
                        })}
                        <DeviceDetailRow name="last-used" label="Last used">
                            {if session.is_current { said("Current session") } else { last_used(&session).into_node() }}
                        </DeviceDetailRow>
                    </div>
                </modal::ContentLayout>
            </modal::Content>
        </modal::Root>
    }
}

/// `index`: its place among the devices that can be marked.
#[component]
fn AuthSessionItem(session: Rc<AuthSession>, index: Option<usize>, list: SelectableSettingsList) -> Node {
    let id = session.id.clone();
    let is_current = session.is_current;
    let selection_mode = list.selection_mode() && !is_current;
    let platform = session.client_platform().unwrap_or(texts::UNKNOWN.into());
    let metadata = [session.client_location(), (!is_current).then(|| last_used(&session))];
    let metadata = metadata.into_iter().flatten().collect::<Vec<_>>().iter().map(Str::as_str).collect::<Vec<_>>().join(" · ");
    let select_props = index.filter(|_| selection_mode).map(|index| list.item_props(&id, index)).unwrap_or_default();
    let open_details = with!((session) move || {
        let session = session.clone();
        modal_commands::push(modal(move || jsx! { <DeviceDetailsModal session={session.clone()} /> }));
    });
    let revoke_click = with!((id) move |e: MouseEvent| {
        if list.select_on_shift(e.shift_key(), &id, index) {
            e.prevent_default();
        } else {
            ask_to_sign_out(vec![id.clone()]);
        }
    });
    let revoke_key = with!((id) move |e: KeyboardEvent| {
        if is_keyboard_activation_key(&e.key()) && list.select_on_shift(e.shift_key(), &id, index) {
            e.prevent_default();
        }
    });
    let title = match session.client_browser() {
        None => platform.into_node(),
        Some(_) => jsx! {
            <>
                {session.client_os().unwrap_or_else(unknown_device_descriptor)}
                <div aria-hidden="true" className={styles::statusDot} data-flx="user.devices-tab.status-dot.status-dot" />
                {platform}
            </>
        },
    };
    jsx! {
        <div className={cx![styles::authSession, (selection_mode, styles::authSessionSelectable)]}
            data-flx="user.devices-tab.auth-session-item.auth-session" {..select_props}>
            <div className={styles::authSessionContent} data-flx="user.devices-tab.auth-session-item.auth-session-content">
                <div className={styles::iconContainer} data-flx="user.devices-tab.auth-session-item.icon-container">
                    {if session.is_mobile() {
                        jsx! { <DeviceMobileIcon className={styles::icon} data-flx="user.devices-tab.auth-session-item.icon" /> }
                    } else {
                        jsx! { <MonitorIcon className={styles::icon} data-flx="user.devices-tab.auth-session-item.icon--2" /> }
                    }}
                </div>
                <div className={styles::authSessionInfo} data-flx="user.devices-tab.auth-session-item.auth-session-info">
                    <span className={styles::authSessionTitle} data-flx="user.devices-tab.auth-session-item.auth-session-title">{title}</span>
                    {(!metadata.is_empty()).then(|| jsx! {
                        <div className={styles::authSessionLocation} data-flx="user.devices-tab.auth-session-item.auth-session-location">
                            <DeviceMetadataLine value={Str::from(metadata)} />
                        </div>
                    })}
                </div>
            </div>
            <div className={styles::authSessionActions} data-flx="user.devices-tab.auth-session-item.auth-session-actions">
                {(!list.selection_mode()).then(|| jsx! {
                    <Tooltip text={tr!("View details")}>
                        <Button square compact variant={ButtonVariant::Secondary} aria-label={tr!("View details")} onClick={open_details}
                            className={styles::infoButton}
                            icon={jsx! { <InfoIcon className={styles::actionIcon} weight={Weight::Bold} data-flx="user.devices-tab.auth-session-item.info-icon" /> }}
                            data-flx="user.devices-tab.auth-session-item.details-button.push" />
                    </Tooltip>
                })}
                {(!is_current && !list.selection_mode()).then(|| jsx! {
                    <Tooltip text={revoke_device_descriptor()}>
                        <Button square compact variant={ButtonVariant::Secondary} aria-label={revoke_device_descriptor()}
                            aria-keyshortcuts="Shift+Enter Shift+Space" onClick={revoke_click} onKeyDown={revoke_key}
                            className={styles::revokeButton}
                            icon={jsx! { <XIcon className={styles::actionIcon} weight={Weight::Bold} data-flx="user.devices-tab.auth-session-item.revoke-icon" /> }}
                            data-flx="user.devices-tab.auth-session-item.revoke-button.push" />
                    </Tooltip>
                })}
                {selection_mode.then(|| jsx! { <SelectionCheckbox checked={list.is_selected(&id)} /> })}
            </div>
        </div>
    }
}

#[component]
fn DevicesTabContent() -> Node {
    let sessions = auth_sessions().auth_sessions();
    let current = sessions.iter().find(|session| session.is_current).cloned();
    let others: Vec<Rc<AuthSession>> = sessions.into_iter().filter(|session| !session.is_current).collect();
    let other_ids: Vec<Str> = others.iter().map(|session| session.id.clone()).collect();
    let list = use_selectable_settings_list(other_ids.clone());
    use_effect((), load);
    let status = auth_sessions().fetch_status();
    if matches!(status, FetchStatus::Idle | FetchStatus::Pending) {
        return jsx! {
            <modal::Content data-flx="user.devices-tab.modal-content.loading">
                <div className={styles::loadingContainer} data-flx="user.devices-tab.loading-container"><Spinner /></div>
            </modal::Content>
        };
    }
    let Some(current) = current.filter(|_| status == FetchStatus::Success) else {
        return jsx! {
            <modal::Content data-flx="user.devices-tab.modal-content.error">
                <StatusSlate icon={WifiSlashIcon::ICON} title={tr!("Network error")}
                    description={tr!("We're having trouble connecting to the space-time continuum. Check your connection and try again.")}
                    actions={vec![StatusAction::new(texts::TRY_AGAIN, load)]} fullHeight />
            </modal::Content>
        };
    };
    let selection_mode = list.selection_mode();
    let selected_count = list.selected_ids().len();
    let several = other_ids.len() > 1;
    let sign_out = if selected_count == 1 { tr!("Sign out 1 device") } else { tr!("Sign out {count} devices", count = selected_count) };
    let items = others.into_iter().enumerate();
    let items: Vec<Node> = items.map(|(index, session)| jsx! {
        <AuthSessionItem key={session.id.clone()} session={&session} index={Some(index)} list={list} />
    }).collect();
    jsx! {
        <>
            <modal::Content data-flx="user.devices-tab.modal-content">
                <SettingsTabContainer>
                    <SettingsTabContent>
                        <SettingsTabSection title={said("Current device")}>
                            <AuthSessionItem session={current} index={None} list={list} />
                        </SettingsTabSection>
                        {(!items.is_empty()).then(|| jsx! {
                            <SettingsTabSection title={said("Other devices")} className={styles::compactDeviceSubsection}>
                                <div className={styles::deviceListBody} data-flx="user.devices-tab.device-list-body">
                                    <p className={styles::selectionHint} data-flx="user.devices-tab.selection-hint">
                                        {said("Hold Shift and press X to mark devices for sign-out. Press Ctrl+A to select all.")}
                                    </p>
                                    <div className={styles::devicesGrid} data-flx="user.devices-tab.devices-grid">{items}</div>
                                </div>
                            </SettingsTabSection>
                        })}
                    </SettingsTabContent>
                </SettingsTabContainer>
            </modal::Content>
            {(selection_mode || several).then(|| jsx! {
                <modal::Footer data-flx="user.devices-tab.modal-footer">
                    {selection_mode.then(|| jsx! {
                        <Button variant={ButtonVariant::Secondary} onClick={move || list.clear_selection()} data-flx="user.devices-tab.button.clear-selection">
                            {clear_selection_descriptor()}
                        </Button>
                    })}
                    {selection_mode.then(|| jsx! {
                        <Button variant={ButtonVariant::Danger} onClick={move || ask_to_sign_out(rx::untracked(|| list.selected_ids()))}
                            data-flx="user.devices-tab.button.sign-out-selected">
                            {sign_out}
                        </Button>
                    })}
                    {(!selection_mode && several).then(|| jsx! {
                        <Button variant={ButtonVariant::Danger} onClick={move || ask_to_sign_out(other_ids.clone())}
                            data-flx="user.devices-tab.button.sign-out-all-other">
                            {said("Sign out all other devices")}
                        </Button>
                    })}
                </modal::Footer>
            })}
        </>
    }
}

#[component]
pub fn LinkedDevicesManagementModal() -> Node {
    jsx! {
        <modal::Root size={ModalSize::Medium} centered data-flx="user.devices-tab.linked-devices-management-modal.modal-root">
            <modal::Header title={said("Devices")} data-flx="user.devices-tab.linked-devices-management-modal.modal-header" />
            <DevicesTabContent />
        </modal::Root>
    }
}
