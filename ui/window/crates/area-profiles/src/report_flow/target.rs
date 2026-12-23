// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/moderation/components/report_flow/ReportFlowModal.tsx and ReportFlowPreview.tsx

//! What is reported, and how it is shown above the questions.

use base::{Id, Str};
use css::ReportFlowPreview as styles;
use shared::avatar::Avatar;
use shared::guild_icon::GuildIcon;
use state::app::report_flow_commands::ReportFlowSubmissionTarget;
use state::messaging::media_proxy_utils::web_app_url;
use state::Message;
use state::slots::{self, MessagePreview, ReportAbout};
use state::user::nickname_utils::{format_user_tag_for_streamer_mode, get_display_name};
use state::{channels, users, User};
use std::rc::Rc;
use ui_base::scroller::{Scroller, Scrollbar};
use view::prelude::*;

#[derive(Clone)]
pub enum Context {
    Message(Rc<Message>),
    About(ReportAbout),
}

impl PartialEq for Context {
    fn eq(&self, other: &Self) -> bool {
        self.submission_target() == other.submission_target()
    }
}

impl Context {
    pub fn kind(&self) -> &'static str {
        self.submission_target().kind()
    }

    pub fn submission_target(&self) -> ReportFlowSubmissionTarget {
        match self {
            Self::Message(message) => {
                ReportFlowSubmissionTarget::Message { channel_id: message.channel_id, message_id: message.id }
            }
            Self::About(ReportAbout::User { user, guild }) => {
                ReportFlowSubmissionTarget::User { user_id: user.id, guild_id: *guild }
            }
            Self::About(ReportAbout::Guild { guild, invite_code }) => {
                ReportFlowSubmissionTarget::Guild { guild_id: guild.id, invite_code: invite_code.clone() }
            }
        }
    }

    /// Whom one may want to block afterwards.
    pub fn reported_user(&self) -> Option<Rc<User>> {
        let user = match self {
            Self::Message(message) if message.webhook_id.is_none() => &message.author,
            Self::About(ReportAbout::User { user, .. }) => user,
            _ => return None,
        };
        (Some(user.id) != users().current_user_id() && !user.system).then(|| user.clone())
    }

    pub fn guild_id(&self) -> Option<Id> {
        match self {
            Self::Message(message) => {
                channels().get_channel(message.channel_id).and_then(|channel| channel.guild_id).or(message.guild_id)
            }
            Self::About(ReportAbout::User { guild, .. }) => *guild,
            Self::About(ReportAbout::Guild { guild, .. }) => Some(guild.id),
        }
    }

    pub fn channel_id(&self) -> Option<Id> {
        match self {
            Self::Message(message) => Some(message.channel_id),
            Self::About(_) => None,
        }
    }

    /// A link to the server's own report page takes along what this is about.
    pub fn link(&self, url: &Str) -> Str {
        let Ok(parsed) = web::Url::new(url) else { return url.clone() };
        if !parsed.pathname().trim_end_matches('/').ends_with("/report") {
            return url.clone();
        }
        let query = parsed.search_params();
        query.set("type", self.kind());
        match self {
            Self::Message(message) => {
                let place = self.guild_id().map_or_else(|| "@me".to_owned(), |guild| guild.to_string());
                let path = format!("/channels/{place}/{}/{}", message.channel_id, message.id);
                query.set("message_link", &web_app_url(&path));
            }
            Self::About(ReportAbout::User { user, .. }) => query.set("user_id", &user.id.to_string()),
            Self::About(ReportAbout::Guild { .. }) => {}
        }
        parsed.href().into()
    }
}

#[component]
pub fn TargetPreview(context: Context) -> Node {
    match context {
        Context::Message(message) => {
            let channel = channels().get_channel(message.channel_id).filter(|_| slots::MESSAGE_PREVIEW.is_filled());
            let Some(channel) = channel else { return Node::default() };
            let shown = MessagePreview { message, channel, place: Default::default() };
            jsx! {
                <Scroller className={styles::messageScroller} scrollbar={Scrollbar::Thin}
                    data-flx="moderation.report-flow.report-flow-preview.report-flow-message-preview.message-scroller">
                    <div className={styles::messageContent}
                        data-flx="moderation.report-flow.report-flow-preview.report-flow-message-preview.message-content">
                        {slots::MESSAGE_PREVIEW.call(shown)}
                    </div>
                </Scroller>
            }
        }
        Context::About(ReportAbout::User { user, guild }) => jsx! {
            <div className={styles::targetCard} data-flx="moderation.report-flow.report-flow-preview.report-flow-user-preview.user-card">
                <Avatar user={&user} size={40} guildId={guild}
                    data-flx="moderation.report-flow.report-flow-preview.report-flow-user-preview.avatar" />
                <div className={styles::targetText} data-flx="moderation.report-flow.report-flow-preview.report-flow-user-preview.user-text">
                    <span className={styles::targetName} data-flx="moderation.report-flow.report-flow-preview.report-flow-user-preview.user-name">
                        {get_display_name(&user)}
                    </span>
                    <span className={styles::targetTag} data-flx="moderation.report-flow.report-flow-preview.report-flow-user-preview.user-tag">
                        {format_user_tag_for_streamer_mode(&user)}
                    </span>
                </div>
            </div>
        },
        Context::About(ReportAbout::Guild { guild, .. }) => jsx! {
            <div className={styles::targetCard} data-flx="moderation.report-flow.report-flow-preview.report-flow-guild-preview.target-card">
                <GuildIcon id={guild.id} name={&guild.name} icon={guild.icon.clone()} sizePx={40.0} aria-hidden={true} />
                <span className={styles::targetName} data-flx="moderation.report-flow.report-flow-preview.report-flow-guild-preview.target-name">
                    {&guild.name}
                </span>
            </div>
        },
    }
}
