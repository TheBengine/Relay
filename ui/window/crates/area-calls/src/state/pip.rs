// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/state/PiP.ts, ui/commands/PiPCommands.ts and
// voice/state/{ScreenSharePiPController.ts, ScreenSharePiPStateMachine.ts}

use super::voice_settings::{voice_settings, ViewSetting};
use crate::engine::connection::connection;
use crate::engine::stream_keys::get_stream_key;
use crate::engine::stream_watch::stream_watch;
use crate::engine::voice_participant_identity::build_voice_participant_identity;
use crate::relay::participants::participants;
use base::{Id, Str};
use host::storage::app;
use rx::{batch, untracked, Obs};
use ::state::{local_voice_state, selected_channel, users};
use ui_base::panes::Corner;

pub const PIP_DEFAULT_WIDTH: f64 = 320.0;
const CORNER_KEY: &str = "pip_corner";
const WIDTH_KEY: &str = "pip_width";

/// The shared screen in the small floating pane.
#[derive(Clone, PartialEq, Debug)]
pub struct PiPContent {
    pub identity: Str,
    pub user: Id,
    pub connection: Str,
    pub channel: Id,
    pub guild: Option<Id>,
}

pub struct PiP {
    content: Obs<Option<PiPContent>>,
    corner: Obs<Corner>,
    width: Obs<f64>,
}

fn parse_width(stored: &str) -> Option<f64> {
    stored.trim().parse().ok().filter(|width: &f64| width.is_finite() && *width > 0.0)
}

rx::store!(pub fn pip() -> PiP = PiP {
    content: Obs::new(None),
    corner: Obs::new(app().get(CORNER_KEY).and_then(|stored| Corner::parse(&stored)).unwrap_or(Corner::BottomRight)),
    width: Obs::new(app().get(WIDTH_KEY).and_then(|stored| parse_width(&stored)).unwrap_or(PIP_DEFAULT_WIDTH)),
};);

impl PiP {
    pub fn content(&self) -> Option<PiPContent> {
        self.content.get()
    }
    pub fn open(&self, content: PiPContent) {
        self.content.set(Some(content));
    }
    pub fn close(&self) {
        self.content.set(None);
    }
    pub fn clear_for_channel(&self, channel: Id) {
        if untracked(|| self.content()).is_some_and(|content| content.channel == channel) {
            self.close();
        }
    }
    pub fn corner(&self) -> Corner {
        self.corner.get()
    }
    pub fn set_corner(&self, corner: Corner) {
        self.corner.set(corner);
        app().set(CORNER_KEY, corner.as_str());
    }
    pub fn width(&self) -> f64 {
        self.width.get()
    }
    pub fn set_width(&self, width: f64) {
        self.width.set(width);
        app().set(WIDTH_KEY, width.to_string());
    }
}

/// `detectScreenSharePiPContent`: the one shown stays, then a watched one, then the own.
fn find_shared_screen(guild: Option<Id>, channel: Id) -> Option<PiPContent> {
    let is_watched = |id: &str| stream_watch().is_watched(&get_stream_key(guild, Some(channel), id));
    let shown = untracked(|| pip().content()).filter(|shown| shown.channel == channel && shown.guild == guild);
    let content = |user: Id, connection: Str| PiPContent {
        identity: build_voice_participant_identity(user, &connection),
        user,
        connection,
        channel,
        guild,
    };
    let own = || {
        let connection = connection().connection_id().filter(|_| local_voice_state().get_self_stream())?;
        Some(content(users().current_user_id()?, connection))
    };
    let watched = || {
        let all = participants().all().into_iter();
        all.filter(|one| !one.is_local && one.screen_share && is_watched(&one.connection)).map(|one| content(one.user, one.connection)).next()
    };
    shown.filter(|shown| is_watched(&shown.connection)).or_else(watched).or_else(own)
}

/// `computeNextMode`: only while another place than the call is on the screen.
fn wanted() -> Option<PiPContent> {
    let (guild, channel) = (connection().guild(), connection().channel()?);
    if voice_settings().is(ViewSetting::DisablePictureInPicture) || selected_channel().current_channel_id() == Some(channel) {
        return None;
    }
    find_shared_screen(guild, channel)
}

pub fn start() {
    rx::reaction(wanted, |next, _| {
        batch(|| match next {
            Some(content) => pip().open(content),
            None => pip().close(),
        });
    })
    .forever();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_width_that_can_be() {
        assert_eq!(["320", "412.5", "0", "-3", "NaN", "wide", ""].map(parse_width), [Some(320.0), Some(412.5), None, None, None, None, None]);
    }
}
