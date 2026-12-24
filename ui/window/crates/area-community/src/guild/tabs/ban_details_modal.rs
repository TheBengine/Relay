// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/moderation/components/modals/BanDetailsModal.tsx

use super::guild_bans_tab::{ban_avatar, ban_name, ban_tag};
use crate::said;
use base::{texts, tr};
use css::BanDetailsModal as styles;
use shared::avatars::Avatar;
use state::guild::guild_commands::GuildBan;
use state::user::date_formatting::get_formatted_short_date;
use state::user::nickname_utils;
use state::users;
use ui::commands::modal_commands;
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant};
use view::prelude::*;

/// Every part of a kind after the first has its number in the name.
fn row(index: usize, label: Node, value: Node) -> Node {
    let number = if index == 1 { String::new() } else { format!("--{index}") };
    jsx! {
        <div className={styles::detailRow} data-flx={format!("moderation.ban-details-modal.detail-row{number}")}>
            <span className={styles::detailLabel} data-flx={format!("moderation.ban-details-modal.detail-label{number}")}>{label}</span>
            <span className={styles::detailValue} data-flx={format!("moderation.ban-details-modal.detail-value{number}")}>{value}</span>
        </div>
    }
}

#[component]
pub fn BanDetailsModal(ban: GuildBan, on_revoke: Callback) -> Node {
    let moderator = ban.moderator_id.and_then(|id| users().get_user(id));
    let revoke = move || {
        on_revoke.run();
        modal_commands::pop_by_type::<BanDetailsModal>();
    };
    let reason = match ban.reason.clone().filter(|reason| !reason.is_empty()) {
        Some(reason) => reason.into_node(),
        None => jsx! {
            <span className={styles::noReason} data-flx="moderation.ban-details-modal.no-reason">{said(tr!("No reason provided"))}</span>
        },
    };
    let by = match moderator {
        Some(moderator) => jsx! {
            <span className={styles::moderator} data-flx="moderation.ban-details-modal.moderator">
                <Avatar user={&moderator} size={20} data-flx="moderation.ban-details-modal.avatar--2" />
                <span data-flx="moderation.ban-details-modal.span">{nickname_utils::get_display_name(&moderator)}</span>
            </span>
        },
        None => jsx! {
            <span className={styles::unknownModerator} data-flx="moderation.ban-details-modal.unknown-moderator">{said(texts::UNKNOWN)}</span>
        },
    };
    jsx! {
        <modal::Root size={ModalSize::Small} centered data-flx="moderation.ban-details-modal.modal-root">
            <modal::Header title={tr!("Ban details")} data-flx="moderation.ban-details-modal.modal-header" />
            <modal::Content data-flx="moderation.ban-details-modal.modal-content">
                <modal::ContentLayout data-flx="moderation.ban-details-modal.modal-content-layout">
                    <div className={styles::userSection} data-flx="moderation.ban-details-modal.user-section">
                        <img src={ban_avatar(&ban)} alt="" className={styles::avatar} data-flx="moderation.ban-details-modal.avatar" />
                        <div className={styles::userInfo} data-flx="moderation.ban-details-modal.user-info">
                            <span className={styles::username} data-flx="moderation.ban-details-modal.username">{ban_name(&ban)}</span>
                            <span className={styles::tag} data-flx="moderation.ban-details-modal.tag">{ban_tag(&ban)}</span>
                        </div>
                    </div>
                    <div className={styles::details} data-flx="moderation.ban-details-modal.details">
                        {row(1, said(tr!("Reason")), reason)}
                        {row(2, said(tr!("Banned on")), get_formatted_short_date(ban.banned_at.ms()).into_node())}
                        {ban.expires_at.map(|at| row(3, texts::EXPIRES.into_node(), get_formatted_short_date(at.ms()).into_node()))}
                        {row(4, said(tr!("Banned by")), by)}
                    </div>
                </modal::ContentLayout>
            </modal::Content>
            <modal::Footer data-flx="moderation.ban-details-modal.modal-footer">
                <Button variant={ButtonVariant::Secondary} onClick={modal_commands::pop} data-flx="moderation.ban-details-modal.button.pop">
                    {texts::CLOSE}
                </Button>
                <Button variant={ButtonVariant::Danger} onClick={revoke} data-flx="moderation.ban-details-modal.button.revoke">
                    {said(tr!("Revoke ban"))}
                </Button>
            </modal::Footer>
        </modal::Root>
    }
}
