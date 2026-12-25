// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/invite/components/modals/InviteModal.tsx, as it is for Relay's communities.
// and useRelayInviteSender of fluxer_app/src/relay/guild_admin/RelaySendInvite.ts
// Left out: groups, invitations without an end, vanity addresses

use crate::channel::channel_icon::ChannelIcon;
use base::wire::Invite;
use base::{tr, Id};
use css::InviteModal as styles;
use css::SelectorModalStyles as selector_styles;
use host::http::{self, Error};
use host::log::Logger;
use icons::{MagnifyingGlassIcon, WarningCircleIcon, WarningIcon, Weight};
use serde_json::{json, Value};
use state::app::endpoints;
use shared::recipient_list::{use_recipient_items, LinkSending, RecipientItem, RecipientKind, RecipientList};
use state::messaging::dm_action_error::show_dm_action_error_modal;
use state::relay::relay_guild_admin::{relay_copy_invite, relay_invite_limits_choosable, relay_invite_terms};
use state::relay::relay_send_invite::relay_send_invite;
use state::{channels, guild_members, guilds, slots, streamer_mode, Channel, Guild};
use std::collections::BTreeSet;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use ui::combobox::{Combobox, ComboboxOption};
use ui::commands::modal_commands;
use ui::components::form::Input;
use ui::components::spinner::Spinner;
use ui::dialogs::alerts::show_generic_error_modal;
use ui::dialogs::shared::CopyLinkSection;
use ui::dialogs::{modal, ModalSize};
use ui::stepped_carousel::SteppedCarousel;
use ui::{Button, ButtonVariant, Trans};
use ui_base::theme::rem_from_px;
use view::prelude::*;

const LOG: Logger = Logger::new("InviteModal");
const DAY: u32 = 86_400;

/// How long an invitation lasts, in seconds, and how many may use it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Limits {
    age: u32,
    uses: u32,
}
const RELAY_LIMITS: Limits = Limits { age: DAY, uses: 1 };

fn max_age_options() -> Vec<(u32, Str)> {
    vec![
        (1800, tr!("30 minutes")),
        (3600, tr!("1 hour")),
        (21_600, tr!("6 hours")),
        (43_200, tr!("12 hours")),
        (DAY, tr!("1 day")),
        (7 * DAY, tr!("7 days")),
    ]
}
fn max_uses_options() -> Vec<(u32, Str)> {
    vec![
        (1, tr!("1 use")),
        (5, tr!("5 uses")),
        (10, tr!("10 uses")),
        (25, tr!("25 uses")),
        (50, tr!("50 uses")),
        (100, tr!("100 uses")),
    ]
}

/// `InviteCommands.create`; without limits Relay sets its own.
async fn create_invite(channel: Id, limits: Option<Limits>) -> Result<Invite, Error> {
    let asked: Value = limits.map_or_else(|| json!({}), |limits| json!({"max_age": limits.age, "max_uses": limits.uses}));
    http::post(endpoints::channel_invites(channel)).json(&asked).send().await
}

#[component]
fn InviteModalUnavailable() -> Node {
    jsx! {
        <modal::Root size={ModalSize::Small} centered data-flx="invite.invite-modal.modal-root">
            <modal::Header title={tr!("Invite friends")} data-flx="invite.invite-modal.modal-header" />
            <modal::Content className={styles::noChannelContent} data-flx="invite.invite-modal.no-channel-content">
                <WarningIcon size={rem_from_px(48)} weight="fill" className={styles::noChannelIcon} data-flx="invite.invite-modal.no-channel-icon" />
                <p className={styles::noChannelText} data-flx="invite.invite-modal.no-channel-text">
                    <Trans>"There are no channels available to create an invite for."</Trans>
                </p>
            </modal::Content>
        </modal::Root>
    }
}

/// Where the invitation leads, and a warning while the community takes nobody in.
fn subtitle(channel: &Rc<Channel>, invites_disabled: bool) -> Node {
    jsx! {
        <>
            <p className={cx![selector_styles::subtitle, styles::channelSubtitle]} data-flx="invite.invite-modal.channel-subtitle">
                <Trans>"Recipients will be taken to "</Trans>
                <ChannelIcon channel={channel.clone()} size="1rem" className={styles::channelIcon}
                    data_flx="invite.invite-modal.render-channel-icon.channel-icon" />
                <Trans>" "</Trans>
                <span className={styles::channelName} data-flx="invite.invite-modal.channel-name"><Trans>{channel.name.clone().unwrap_or_default()}</Trans></span>
            </p>
            {invites_disabled.then(|| jsx! {
                <div className={styles::warningContainer} data-flx="invite.invite-modal.warning-container">
                    <WarningCircleIcon className={styles::warningIcon} weight="fill" data-flx="invite.invite-modal.warning-icon" />
                    <p className={styles::warningText} data-flx="invite.invite-modal.warning-text">
                        <Trans>"Invites are paused in this community by an admin. While this invite can be created, it cannot be accepted until invites are re-enabled."</Trans>
                    </p>
                </div>
            })}
        </>
    }
}

/// `useRelayInviteSender`: Relay makes and sends an invitation for each friend.
fn use_relay_invite_sender(guild: Id) -> LinkSending {
    let sending_to = use_state(Rc::<BTreeSet<Id>>::default);
    let sent_to = use_state(Rc::<BTreeSet<Id>>::default);
    let send = Callback::new(move |item: RecipientItem| {
        let user = item.user.id;
        sending_to.update(|ids| { Rc::make_mut(ids).insert(user); });
        view::spawn(async move {
            match relay_send_invite(guild, user, item.channel_id).await {
                Ok(()) => sent_to.update(|ids| { Rc::make_mut(ids).insert(user); }),
                Err(error) if error.code.is_some() => show_dm_action_error_modal(&error),
                Err(_) => show_generic_error_modal(None, tr!("Couldn't send invite. Try again.")),
            }
            sending_to.update(|ids| { Rc::make_mut(ids).remove(&user); });
        });
    });
    LinkSending { sending_to: sending_to.get(), sent_to: sent_to.get(), send }
}

/// What the copied invitation allows; only an open community has options to edit.
fn terms(guild: Id, applied: Limits, edit: impl Fn() + 'static) -> Node {
    jsx! {
        <p className={styles::expirationText} data-flx="invite.invite-modal.relay-terms">
            {relay_invite_terms(guild, applied.uses, applied.age)}
            {relay_invite_limits_choosable(guild).then(|| jsx! {
                <>
                    {" "}
                    <button type="button" onClick={edit} className={styles::editLink} data-flx="invite.invite-modal.relay-edit-link">
                        <Trans>"Edit invite link"</Trans>
                    </button>
                </>
            })}
        </p>
    }
}

fn number_box(label: Str, options: Vec<(u32, Str)>, value: u32, set: impl Fn(u32) + 'static, data_flx: &'static str) -> Node {
    let options: Vec<_> = options.into_iter().map(|(value, label)| ComboboxOption::new(value.to_string(), label)).collect();
    let change = move |value: Option<Str>| {
        if let Some(value) = value.and_then(|value| value.parse().ok()) {
            set(value);
        }
    };
    jsx! { <Combobox label={label} options={options} value={Str::from(value.to_string())} onChange={change} data-flx={data_flx} /> }
}

#[component]
fn InviteModalContent(channel: Rc<Channel>, guild: Rc<Guild>) -> Node {
    let (channel_id, guild_id) = (channel.id, guild.id);
    let invite = use_state(|| None::<Str>);
    let loading = use_state(|| true);
    let editing = use_state(|| false);
    let applied = use_state(|| RELAY_LIMITS);
    let limits = use_state(|| RELAY_LIMITS);
    let load = Callback::new(move |limits: Option<Limits>| {
        loading.set(true);
        view::spawn(async move {
            match create_invite(channel_id, limits).await {
                Ok(made) => invite.set(Some(made.code)),
                Err(error) => LOG.error(format!("Failed to create invite: {error}")),
            }
            loading.set(false);
        });
    });
    use_effect(channel_id, with!((load) move || load.call(None)));
    let generate = move || {
        let chosen = rx::untracked(|| limits.get());
        load.call(Some(chosen));
        applied.set(chosen);
        editing.set(false);
    };
    let copy = Callback::new(move |()| -> Pin<Box<dyn Future<Output = bool>>> {
        let code = rx::untracked(|| invite.get());
        Box::pin(async move {
            match code {
                Some(code) => relay_copy_invite(&code).await,
                None => false,
            }
        })
    });
    let search = use_state(Str::default);
    let sending = use_relay_invite_sender(guild_id);
    let all = use_recipient_items();
    let has_friends = !all.is_empty();
    // An invitation is for one person, so groups are not offered.
    let is_outside = |item: &RecipientItem| item.kind != RecipientKind::GroupDm && guild_members().get_member(guild_id, item.user.id).is_none();
    let recipients: Vec<_> = all.into_iter().filter(is_outside).collect();
    let nobody_listed = recipients.is_empty();
    let is_editing = editing.get();
    let hides_links = streamer_mode().should_hide_invite_links();
    let title = if is_editing { tr!("Invite link settings") } else { tr!("Invite friends to {guildName}", guildName = guild.name.clone()) };
    let page = if is_editing {
        let now = limits.get();
        jsx! {
            <div className={styles::detailedView} data-flx="invite.invite-modal.advanced-view">
                {number_box(tr!("Expire after"), max_age_options(), now.age, move |age| limits.set(Limits { age, ..now }),
                    "invite.invite-modal.select.set-is-max-age-custom")}
                {number_box(tr!("Max number of uses"), max_uses_options(), now.uses, move |uses| limits.set(Limits { uses, ..now }),
                    "invite.invite-modal.select.set-is-max-uses-custom")}
            </div>
        }
    } else {
        let empty = if has_friends { jsx! { <Trans>"Your friends are already in this community."</Trans> } } else { Node::Empty };
        jsx! {
            <RecipientList recipients={recipients} sendingTo={sending.sending_to} sentTo={sending.sent_to} onSend={sending.send}
                defaultButtonLabel={tr!("Invite")} sentButtonLabel={tr!("Sent")} buttonClassName={styles::inviteButton}
                scrollerKey="invite-modal-friend-list-scroller" searchQuery={search.get()}
                onSearchQueryChange={move |query: Str| search.set(query)} showSearchInput={false} emptyText={empty} />
        }
    };
    let content = if loading.get() {
        jsx! { <div className={styles::loadingContainer} data-flx="invite.invite-modal.loading-container"><Spinner data-flx="invite.invite-modal.spinner" /></div> }
    } else {
        jsx! {
            <SteppedCarousel step={if is_editing { "advanced" } else { "recipients" }} steps={vec!["recipients".into(), "advanced".into()]}
                data-flx="invite.invite-modal.stepped-carousel">
                {page}
            </SteppedCarousel>
        }
    };
    let footer = if is_editing {
        jsx! {
            <modal::Footer data-flx="invite.invite-modal.modal-footer--3">
                <Button variant={ButtonVariant::Secondary} onClick={move || editing.set(false)} data-flx="invite.invite-modal.button.set-show-advanced">
                    <Trans>"Cancel"</Trans>
                </Button>
                <Button onClick={generate} data-flx="invite.invite-modal.button.generate-new"><Trans>"Create new link"</Trans></Button>
            </modal::Footer>
        }
    } else {
        let label = if hides_links {
            jsx! { <>{tr!("Invite link is hidden while sharing:")}</> }
        } else {
            // "Or" only below friends to choose from.
            jsx! { <>{if nobody_listed { tr!("Send this link to a friend:") } else { tr!("Or send an invite link to a friend:") }}</> }
        };
        let select = move |event: MouseEvent| {
            if let Some(input) = event.current_target().dyn_ref::<web::HtmlInputElement>().filter(|_| !hides_links) {
                input.select();
            }
        };
        // The page holds a handle; the core copies the real invitation.
        let value: Str = if invite.get().is_some() { "Relay invitation link".into() } else { Str::default() };
        jsx! {
            <modal::Footer className={selector_styles::selectorFooter} data-flx="invite.invite-modal.modal-footer--2">
                <CopyLinkSection label={label} value={value} onCopy={copy} copyDisabled={hides_links} onClick={select}
                    placeholder={tr!("Invite link")}>
                    {terms(guild_id, applied.get(), move || editing.set(true))}
                </CopyLinkSection>
            </modal::Footer>
        }
    };
    let disabled = guild.has_feature("INVITES_DISABLED");
    let header = || {
        // Said before inviting someone to a community that is not end-to-end encrypted.
        let says_kind = relay_invite_limits_choosable(guild_id) && slots::RELAY_KIND_NOTICE.is_filled();
        let glass = jsx! {
            <MagnifyingGlassIcon size={rem_from_px(20)} weight={Weight::Bold} className={selector_styles::searchIcon}
                data-flx="invite.invite-modal.magnifying-glass-icon" />
        };
        jsx! {
            <>
                {subtitle(&channel, disabled)}
                {says_kind.then(|| slots::RELAY_KIND_NOTICE.call((guild_id, "margin-top", 12)))}
                <div className={selector_styles::headerSearch} data-flx="invite.invite-modal.div">
                    <Input value={search.get()} onChange={move |event: AnyEvent| search.set(event.value().into())} placeholder={tr!("Search friends")}
                        leftIcon={glass} className={selector_styles::headerSearchInput} data-flx="invite.invite-modal.input.set-search-query" />
                </div>
            </>
        }
    };
    jsx! {
        <modal::Root size={ModalSize::Small} centered className={selector_styles::selectorRoot} data-flx="invite.invite-modal.modal-root--2">
            <modal::Header title={title} data-flx="invite.invite-modal.modal-header--2">
                {(!is_editing).then(header)}
            </modal::Header>
            <modal::Content className={selector_styles::selectorContent} data-flx="invite.invite-modal.modal-content">{content}</modal::Content>
            {footer}
        </modal::Root>
    }
}

#[component]
fn InviteModal(channel: Id) -> Node {
    let channel = channels().get_channel(channel);
    let guild = channel.as_ref().and_then(|channel| guilds().get_guild(channel.guild_id?));
    match channel.zip(guild) {
        Some((channel, guild)) => jsx! { <InviteModalContent channel={channel} guild={guild} /> },
        None => jsx! { <InviteModalUnavailable /> },
    }
}

pub fn open(channel: Id) {
    modal_commands::push(move || jsx! { <InviteModal channel={channel} /> });
}
