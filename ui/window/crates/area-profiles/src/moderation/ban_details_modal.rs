// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/moderation/components/modals/BanDetailsModal.tsx

use base::tr;
use css::BanDetailsModal as styles;
use shared::avatar::Avatar;
use state::guild::guild_commands::{GuildBan, GuildBanUser};
use state::user::avatar_utils::get_user_avatar_url;
use state::user::date_formatting::get_formatted_short_date;
use state::user::nickname_utils::get_display_name;
use state::{users, User};
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant, Trans};
use view::prelude::*;

fn banned_user(user: &GuildBanUser) -> User {
    User {
        id: user.id,
        username: user.username.clone(),
        discriminator: user.discriminator.clone(),
        global_name: user.global_name.clone(),
        avatar: user.avatar.clone(),
        bot: user.bot,
        ..User::default()
    }
}

#[component]
pub fn BanDetailsModal(ban: Rc<GuildBan>, on_revoke: Option<Callback<()>>) -> Node {
    let user = use_memo(ban.user.id, || banned_user(&ban.user));
    let moderator = ban.moderator_id.and_then(|id| users().get_user(id));
    let row = |label: Str, value: Node| jsx! {
        <div className={styles::detailRow} data-flx="moderation.ban-details-modal.detail-row">
            <span className={styles::detailLabel} data-flx="moderation.ban-details-modal.detail-label"><Trans>{label}</Trans></span>
            <span className={styles::detailValue} data-flx="moderation.ban-details-modal.detail-value">{value}</span>
        </div>
    };
    let reason = match ban.reason.as_ref().filter(|reason| !reason.is_empty()) {
        Some(reason) => jsx! { <>{reason}</> },
        None => jsx! {
            <span className={styles::noReason} data-flx="moderation.ban-details-modal.no-reason"><Trans>{tr!("No reason provided")}</Trans></span>
        },
    };
    let by = match &moderator {
        Some(moderator) => jsx! {
            <span className={styles::moderator} data-flx="moderation.ban-details-modal.moderator">
                <Avatar user={moderator} size={20} />
                <span data-flx="moderation.ban-details-modal.span">{get_display_name(moderator)}</span>
            </span>
        },
        None => jsx! {
            <span className={styles::unknownModerator} data-flx="moderation.ban-details-modal.unknown-moderator"><Trans>{tr!("Unknown")}</Trans></span>
        },
    };
    jsx! {
        <modal::Root size={ModalSize::Small} centered={true} data-flx="moderation.ban-details-modal.modal-root">
            <modal::Header title={tr!("Ban details")} data-flx="moderation.ban-details-modal.modal-header" />
            <modal::Content data-flx="moderation.ban-details-modal.modal-content">
                <modal::ContentLayout data-flx="moderation.ban-details-modal.modal-content-layout">
                    <div className={styles::userSection} data-flx="moderation.ban-details-modal.user-section">
                        <img src={get_user_avatar_url(user.id, user.avatar.as_deref(), false, None)} alt="" className={styles::avatar} data-flx="moderation.ban-details-modal.avatar" />
                        <div className={styles::userInfo} data-flx="moderation.ban-details-modal.user-info">
                            <span className={styles::username} data-flx="moderation.ban-details-modal.username">{get_display_name(&user)}</span>
                            <span className={styles::tag} data-flx="moderation.ban-details-modal.tag">{super::tag_of(&user)}</span>
                        </div>
                    </div>
                    <div className={styles::details} data-flx="moderation.ban-details-modal.details">
                        {row(tr!("Reason"), reason)}
                        {row(tr!("Banned on"), jsx! { <>{get_formatted_short_date(ban.banned_at.ms())}</> })}
                        {ban.expires_at.map(|at| row(tr!("Expires"), jsx! { <>{get_formatted_short_date(at.ms())}</> }))}
                        {row(tr!("Banned by"), by)}
                    </div>
                </modal::ContentLayout>
            </modal::Content>
            {match on_revoke {
                Some(on_revoke) => jsx! {
                    <modal::Footer data-flx="moderation.ban-details-modal.modal-footer">
                        <Button variant={ButtonVariant::Secondary} onClick={|| modal_commands::pop()} data-flx="moderation.ban-details-modal.button.pop">
                            {tr!("Close")}
                        </Button>
                        <Button variant={ButtonVariant::Danger} data-flx="moderation.ban-details-modal.button.revoke"
                            onClick={move || {
                                on_revoke.call(());
                                modal_commands::pop_by_type::<BanDetailsModal>();
                            }}>
                            <Trans>{tr!("Revoke ban")}</Trans>
                        </Button>
                    </modal::Footer>
                },
                None => Node::Empty,
            }}
        </modal::Root>
    }
}
