// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/AccountSecurityTab.tsx and account_security_tab/{AccountSecurityCard,
// AccountSecuritySections,AccountTab,SecurityTab}.tsx

//! "Account". Email, single sign-on, Fluxer's two-factor codes and passkeys, the recovery kit, other apps and the danger
//! zone are not offered by Relay and left out.

use super::blocked_users_tab::BlockedUsersContent;
use super::devices_tab::LinkedDevicesManagementModal;
use super::said;
use crate::user::password_change_modal::PasswordChangeModal;
use crate::user::streamer_mode_gate::StreamerModeGate;
use base::constants::account_tier_constants::account_verification_needs;
use base::{texts, tr};
use css::AccountSecurityCard as styles;
use state::user::date_formatting::get_relative_date_string;
use state::user::settings_utils::settings_navigation_groups::{get_account_section_for_legacy_section, get_account_section_for_nested_tab};
use state::user::settings_utils::settings_tab_components::{get_settings_tab_addition, SettingsTabPage};
use state::{streamer_mode, users, User};
use std::rc::Rc;
use ui::commands::modal_commands::{self, modal};
use ui::dialogs::shared::{SettingsSection, SettingsTabContainer, SettingsTabContent};
use ui::{Button, ButtonVariant};
use view::prelude::*;

#[component]
fn AccountSecurityCard(title: Node, aria_label: Option<Str>, description: Node, children: Node) -> Node {
    let title_id = use_id();
    let has_title = !title.is_empty();
    jsx! {
        <section className={cx![styles::card, (!has_title, styles::headerless)]} aria-labelledby={has_title.then(|| title_id.clone())}
            aria-label={aria_label.filter(|_| !has_title)} data-flx="user.account-security-card.card">
            {has_title.then(|| jsx! {
                <div className={styles::header} data-flx="user.account-security-card.header">
                    <div className={styles::headerText} data-flx="user.account-security-card.header-text">
                        <div className={styles::titleRow} data-flx="user.account-security-card.title-row">
                            <h4 id={title_id} className={styles::title} data-flx="user.account-security-card.title">{title}</h4>
                        </div>
                        {(!description.is_empty()).then(|| jsx! {
                            <p className={styles::description} data-flx="user.account-security-card.description">{description}</p>
                        })}
                    </div>
                </div>
            })}
            {(!children.is_empty()).then(|| jsx! {
                <div className={styles::rows} data-flx="user.account-security-card.rows">{children}</div>
            })}
        </section>
    }
}

#[component]
fn AccountSecurityRow(label: Node, description: Node, children: Node) -> Node {
    jsx! {
        <div className={styles::row} data-flx="user.account-security-card.row">
            <div className={styles::rowText} data-flx="user.account-security-card.row-text">
                <span className={styles::rowLabel} data-flx="user.account-security-card.row-label">{label}</span>
                {(!description.is_empty()).then(|| jsx! {
                    <span className={styles::rowDescription} data-flx="user.account-security-card.row-description">{description}</span>
                })}
            </div>
            {(!children.is_empty()).then(|| jsx! {
                <div className={styles::rowActions} data-flx="user.account-security-card.row-actions">{children}</div>
            })}
        </div>
    }
}

#[component]
fn AccountTabContent(user: Rc<User>) -> Node {
    let need = user.verification_need();
    let last_changed = user.password_last_changed_at.cloned().map(|at| said(tr!("Last changed: {date}", date = get_relative_date_string(at.ms()))));
    let change = || modal_commands::push(modal(|| jsx! { <PasswordChangeModal /> }));
    jsx! {
        <AccountSecurityCard ariaLabel={tr!("Sign-in methods")}>
            {(need.as_deref() != Some(account_verification_needs::ADD_EMAIL)).then(|| jsx! {
                <AccountSecurityRow label={said(texts::PASSWORD)} description={last_changed.into_node()}>
                    <Button variant={ButtonVariant::Secondary} small onClick={change}
                        data-flx="user.account-security-tab.account-tab.account-tab-content.button.change-password">
                        {said("Change password")}
                    </Button>
                </AccountSecurityRow>
            })}
        </AccountSecurityCard>
    }
}

#[component]
fn SecurityTabContent() -> Node {
    let manage = || modal_commands::push(modal(|| jsx! { <LinkedDevicesManagementModal /> }));
    jsx! {
        <AccountSecurityCard title={tr!("Apps and devices")} description={tr!("Manage apps and devices with access to your account")}>
            <AccountSecurityRow label={tr!("Devices")}
                description={tr!("Review signed-in devices and sign out of sessions you don't recognise.")}>
                <Button variant={ButtonVariant::Secondary} small aria-label={tr!("Manage devices")} onClick={manage}
                    data-flx="user.account-security-tab.security-tab.security-tab-content.account-access.button.manage-linked-devices">
                    {said("Manage")}
                </Button>
            </AccountSecurityRow>
        </AccountSecurityCard>
    }
}

#[component]
pub fn AccountSecurityTab(page: SettingsTabPage) -> Node {
    let Some(user) = users().current_user() else { return Node::Empty };
    if streamer_mode().should_hide_personal_information() {
        return jsx! {
            <SettingsTabContainer><SettingsTabContent><StreamerModeGate /></SettingsTabContent></SettingsTabContainer>
        };
    }
    let target = get_account_section_for_nested_tab(Some(page.tab)).or_else(|| get_account_section_for_legacy_section(page.initial_subtab.as_deref()));
    let is_claimed = user.is_claimed();
    jsx! {
        <SettingsTabContainer>
            <SettingsTabContent>
                <SettingsSection id="account" title={tr!("Sign-in details")}>
                    <AccountTabContent user={user} />
                </SettingsSection>
                <SettingsSection id="security" title={tr!("Security")} defaultExpanded={target == Some("security")}>
                    <SecurityTabContent />
                </SettingsSection>
                {is_claimed.then(|| jsx! {
                    <SettingsSection id="blocked_users" title={tr!("Blocked users")} defaultExpanded={target == Some("blocked_users")}>
                        <BlockedUsersContent />
                    </SettingsSection>
                })}
                {get_settings_tab_addition(page)}
            </SettingsTabContent>
        </SettingsTabContainer>
    }
}
