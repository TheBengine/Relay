// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the server's events mean for parts of the window that are not in this crate. The source calls their stores
//! in the middle of its handlers; here they are told at the same moment.

use base::wire::{self, Relationship};
use base::{Id, Str};
use host::gateway::event;
use std::cell::RefCell;
use std::rc::Rc;

/// Everything of the server is shared, so it can be kept without copying.
#[derive(Clone, Debug)]
pub enum News {
    // Calls and stages.
    /// Everything starts anew: regions of calls, who is in which voice channel, stages, connected accounts, calls.
    /// Channels, members, permissions and read states of this READY are in the stores already.
    Ready(Rc<event::Ready>),
    /// A community came or was read again: its voice states and stages.
    GuildCreated(Rc<wire::GuildReady>),
    /// `StageChannels.noteVoiceState` and all that follows in `VoiceStateUpdate.ts`. The member is in the store already.
    VoiceState(Rc<wire::VoiceState>),
    VoiceServer(Rc<event::VoiceServer>),
    VoiceSignal(Rc<event::VoiceSignal>),
    VoiceJoinQueued(Rc<event::VoiceJoinQueued>),
    /// Voice states and stage counts of a community that is not looked at.
    PassiveVoice(Rc<event::PassiveUpdates>),
    CallCreated(Rc<wire::Call>),
    CallChanged(Rc<wire::Call>),
    CallEnded(Id),
    /// `CallState.handleCallParticipants`: a message says who is in the call.
    CallParticipants { channel_id: Id, participants: Vec<Id> },
    StageInstance(Rc<wire::StageInstance>),
    StageInstanceGone(Rc<wire::StageInstance>),
    StageCounts(Rc<wire::StageCounts>),
    StageAudience(Rc<event::StageAudienceList>),
    StageVoiceStates(Rc<event::StageVoiceStates>),
    /// `refreshStageInstance`: a stage channel came.
    StageChannelCreated(Id),
    /// `refreshMicrophonePublishSettingsForChannel`
    BitrateChanged(Id),
    EntranceSound(Rc<event::EntranceSound>),
    /// `reportGatewayErrorToVoice`
    GatewayError { code: Str, message: Str },

    // Settings.
    /// Which of the sessions of this account this window is.
    AuthSession(Option<Str>),
    Connections(Rc<event::UserConnections>),
    WebhooksChanged { guild_id: Id, channel_id: Id },

    // Messages.
    /// `Notification.handleMessageCreate`, then `handleIncomingTtsMessage`. The message is in the stores already.
    MessageCreated(Rc<wire::Message>),
    /// `Notification.handleMessageAck`
    MessagesRead(Id),
    /// `Notification.handleMessageDelete` and the same of what is read aloud.
    MessagesDeleted { channel_id: Id, ids: Vec<Id> },
    /// `RollingTypingStore.start`
    TypingStarted { channel_id: Id, user_id: Id },
    /// `RollingTypingStore.remove`
    TypingStopped { channel_id: Id, user_id: Id },
    /// `RollingTypingStore.reset`: the connection came (back).
    TypingReset,
    /// `Notification.handleRelationshipNotification`; `updated`: it was there before.
    Relationship { relationship: Rc<Relationship>, updated: bool },

    // Everything.
    /// `QuickSwitcher.recomputeIfOpen`: communities, channels, people or unread marks are others now.
    PlacesChanged,
    /// `Nagbar.handleGuildUpdate`
    GuildChanged(Id),
    /// Calls, stages and webhooks forget it. `unavailable`: it only cannot be reached now.
    GuildGone { guild_id: Id, unavailable: bool },
    /// Picture in picture, calls, stages and webhooks forget it.
    ChannelGone(Id),
    /// Nothing goes on: layers close, a call ends, and [`crate::runtime_crash`] has the reason.
    FatalCrash,
}

type Listener = Rc<dyn Fn(&News)>;
thread_local! { static LISTENERS: RefCell<Vec<Listener>> = const { RefCell::new(Vec::new()) }; }

/// For the whole life of the page. Everything told by one event of the server is one [`rx::batch`].
pub fn on_news(listen: impl Fn(&News) + 'static) {
    LISTENERS.with_borrow_mut(|all| all.push(Rc::new(listen)));
}

pub(crate) fn tell(news: News) {
    let all = LISTENERS.with_borrow(Clone::clone);
    all.iter().for_each(|listen| listen(&news));
}
