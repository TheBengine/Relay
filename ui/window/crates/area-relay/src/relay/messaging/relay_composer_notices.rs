// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/messaging/RelayComposerNotices.tsx

use base::{tr, Id};
use css::RelayMessaging as styles;
use icons::{LockSimpleOpenIcon, ShieldWarningIcon, Weight, XIcon};
use state::relay::relay_messaging::{relay_messaging, SendWait, Standing};
use crate::relay::screens::open_encryption;
use ui::{Button, ButtonVariant};
use view::prelude::*;

/// Bars above the composer: why the last message is waiting, and the choice to go on without end-to-end encryption
/// in a community whose owner turned it off, with a reminder afterwards.
#[component]
pub fn RelayComposerNotices(channel: Id, guild: Option<Id>) -> Node {
    let store = relay_messaging();
    use_effect((channel, guild), move || match guild {
        Some(guild) => store.load(guild),
        None => store.load_direct(channel),
    });
    // A direct conversation is as open as the community it is in.
    let guild = guild.or_else(|| store.guild_of_direct(channel));
    let wait = store.wait_of(channel).map(|wait| waiting(channel, wait));
    let protection = guild.and_then(|guild| Some((guild, store.protection_of(guild)?)));
    let about = protection.and_then(|(guild, protection)| match protection.standing {
        Standing::NeedsDecision if !store.is_kept(guild, protection.revision) => Some(decide(guild, protection.revision)),
        Standing::Accepted => Some(reminder()),
        _ => None,
    });
    if wait.is_none() && about.is_none() {
        return Node::Empty;
    }
    jsx! { <div className={styles::notices}>{wait}{about}</div> }
}

fn waiting(channel: Id, wait: SendWait) -> Node {
    jsx! {
        <div key="wait" className={styles::bar} role="status" data-flx="relay.messaging.send-wait">
            <ShieldWarningIcon weight={Weight::Bold} className={styles::barIcon} aria-hidden="true" />
            <div className={styles::barBody}>
                <div className={styles::barTitle}>{wait.headline}</div>
                <div className={styles::barText}>{wait.next}</div>
            </div>
            <div className={styles::barActions}>
                <Button small variant={ButtonVariant::Secondary} onClick={open_encryption}>{tr!("Encryption settings")}</Button>
                <Button square small variant={ButtonVariant::Ghost} icon={jsx! { <XIcon weight={Weight::Bold} /> }} aria-label={tr!("Dismiss")}
                    onClick={move || relay_messaging().dismiss_wait(channel)} />
            </div>
        </div>
    }
}

fn decide(guild: Id, revision: i64) -> Node {
    let store = relay_messaging();
    jsx! {
        <div key="decide" className={styles::bar} data-flx="relay.messaging.consent">
            <LockSimpleOpenIcon weight={Weight::Bold} className={styles::barIcon} aria-hidden="true" />
            <div className={styles::barBody}>
                <div className={styles::barTitle}>{tr!("The owner turned off end-to-end encryption")}</div>
                <div className={styles::barText}>
                    {tr!("Your messages stay encrypted until you accept. If you accept, messages, files and calls in this community can be read by whoever runs the server.")}
                </div>
            </div>
            <div className={styles::barActions}>
                <Button small onClick={move || store.keep(guild, revision)}>{tr!("Keep encryption")}</Button>
                <Button small variant={ButtonVariant::Secondary} submitting={store.busy()} onClick={move || store.allow_plain(guild)}>
                    {tr!("Accept and continue")}
                </Button>
                <Button small variant={ButtonVariant::Ghost} onClick={open_encryption}>{tr!("Details")}</Button>
            </div>
        </div>
    }
}

fn reminder() -> Node {
    jsx! {
        <div key="open" className={styles::line} data-flx="relay.messaging.open-reminder">
            <LockSimpleOpenIcon weight={Weight::Bold} className={styles::lineIcon} aria-hidden="true" />
            <span className={styles::lineTitle}>{tr!("Not end-to-end encrypted")}</span>
            <span className={styles::lineText}>{tr!("Messages, files and calls here can be read by whoever runs the server.")}</span>
            <Button small variant={ButtonVariant::Ghost} onClick={open_encryption}>{tr!("Review")}</Button>
        </div>
    }
}
