// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/hooks/useTextareaSubmit.ts, without editing in the composer (mobile)

use super::mention_confirmation::check_mention_confirmation;
use super::use_message_submission::{account_owns_active_view, OutgoingMessage};
use crate::typing::rolling_typing_sender::stop_typing;
use crate::utils::command_utils::{does_command_send_current_channel_message, execute_command, say_in_channel, ParsedCommand};
use crate::utils::lexical_message_command::{resolve_lexical_message_command, LexicalMessageCommandResolution as Resolution};
use crate::utils::reaction_shorthand_utils::{get_reaction_shorthand_target_id, parse_reaction_shorthand};
use crate::utils::replace_command_utils::{execute_replace_command, parse_replace_command, ReplaceCommand};
use crate::utils::typed_emoji_shortcode_utils::resolve_typed_emoji_shortcodes;
use base::wire::Sticker;
use base::{tr, Id};
use editor::composer::blockquote_lines::drop_trailing_empty_blockquote_lines;
use editor::composer::composer_handle::ComposerHandle;
use editor::composer::markdown_spans::DEFAULT_COMPOSER_MARKDOWN_FLAGS;
use editor::composer::textarea_segment_manager::TextareaSegmentManager;
use editor::core::wide::Wide;
use markdown::text::refs::parse_message_markdown_refs;
use markdown_ast::EmojiKind;
use state::channel::channel_sticker_commands::remove_pending_sticker;
use state::expressions::expression_permission_utils::check_emoji_availability_with_guild_fallback;
use state::messaging::composer_key::ComposerKey;
use state::messaging::mention_confirmation_state_machine::MentionConfirmationInfo;
use state::messaging::message_request_utils::can_submit_message;
use state::messaging::{draft_commands, message_commands, reaction_commands};
use state::{channel_sticker, channels, emoji, messaging_messages};
use std::rc::Rc;
use ui_base::accessibility::accessibility;
use view::prelude::*;

#[derive(Clone)]
pub struct TextareaSubmit {
    pub draft_owner: Option<Str>,
    pub channel_id: Id,
    pub guild_id: Option<Id>,
    /// Where the draft is kept.
    pub draft_key: ComposerKey,
    /// Also reactions (`+:name:`) and `s/old/new`.
    pub commands_enabled: bool,
    pub value: State<Wide>,
    pub segment_manager: Ref<TextareaSegmentManager>,
    pub handle: Ref<Option<ComposerHandle>>,
    pub is_slowmode_active: bool,
    pub attachment_count: usize,
    pub has_pending_sticker: bool,
    pub send: Callback<OutgoingMessage, bool>,
    pub on_mention_confirmation_needed: Callback<MentionConfirmationInfo>,
}

/// The empty field, a reaction and a command that sends nothing here may go while others wait.
pub fn should_block_submission_for_slowmode(is_slowmode_active: bool, command: &Resolution, has_replace_command: bool) -> bool {
    is_slowmode_active
        && !has_replace_command
        && match command {
            Resolution::NoCommand => true,
            Resolution::InvalidCommand => false,
            Resolution::ValidCommand(command) => does_command_send_current_channel_message(command),
        }
}

impl TextareaSubmit {
    fn empty_the_field(&self) {
        self.value.set(Wide::default());
        self.segment_manager.update(TextareaSegmentManager::clear);
        draft_commands::delete_draft(self.draft_owner.as_deref(), &self.draft_key);
        stop_typing(self.channel_id);
    }

    fn resolve_typed_emojis(&self, content: &Wide) -> Str {
        let channel = channels().get_channel(self.channel_id);
        resolve_typed_emoji_shortcodes(content, channel.as_deref(), self.guild_id).text().into()
    }

    /// Whether an emoji in it may not be used here; the person has been told then.
    fn has_unavailable_emoji(&self, content: &str) -> bool {
        let channel = channels().get_channel(self.channel_id);
        for kind in parse_message_markdown_refs(content).emojis {
            let EmojiKind::Custom { id, .. } = kind else { continue };
            let Some(found) = Id::parse(&id).and_then(|id| emoji().get_emoji_by_id(id)) else { continue };
            let availability = check_emoji_availability_with_guild_fallback(&found, channel.as_deref(), self.guild_id);
            if availability.can_use {
                continue;
            }
            if let Some(reason) = availability.lock_reason {
                say_in_channel(self.channel_id, reason);
            }
            return true;
        }
        false
    }

    fn send_with_pending_sticker(&self, content: Str, tts: bool) {
        let sticker: Option<Rc<Sticker>> = channel_sticker().get_pending_sticker(self.channel_id);
        let stickers = sticker.iter().map(|sticker| crate::components::channel_stickers_area::message_sticker(sticker)).collect();
        let was_sent = self.send.call(OutgoingMessage { content, stickers, tts, ..Default::default() });
        if was_sent && sticker.is_some() {
            remove_pending_sticker(self.channel_id);
        }
    }

    /// Asks first when many would be told; answers whether it asked.
    async fn check_and_send(&self, content: Str, source: &Str, tts: bool) -> bool {
        if rx::untracked(|| self.has_unavailable_emoji(&content)) {
            return false;
        }
        let asked = check_mention_confirmation(self.channel_id, self.guild_id, &content, source, tts).await;
        let has_asked = asked.is_some();
        rx::untracked(|| match asked {
            Some(info) => self.on_mention_confirmation_needed.call(info),
            None => self.send_with_pending_sticker(content, tts),
        });
        has_asked
    }

    async fn run_command(self, command: ParsedCommand) {
        let is_msg = matches!(command, ParsedCommand::Msg { .. });
        match execute_command(command, self.channel_id, self.guild_id).await {
            Ok(()) => rx::untracked(|| {
                self.empty_the_field();
                if !is_msg {
                    message_commands::stop_reply(self.channel_id);
                }
            }),
            Err(detail) => say_in_channel(self.channel_id, tr!("Couldn't run that command: {detail}", detail)),
        }
    }

    fn replace_in_last_message(&self, command: &ReplaceCommand) {
        if let Some(last) = messaging_messages().get_last_editable_message(self.channel_id) {
            let next: Str = execute_replace_command(&last.content, command).into();
            if next != last.content {
                let message = last.clone();
                let submit = move || {
                    let (message, next) = (message.clone(), next.clone());
                    view::spawn(async move {
                        let mentions = message.allowed_mentions.clone();
                        message_commands::edit(message.channel_id, message.id, Some(next), None, mentions, None).await;
                    });
                };
                message_commands::confirm_published_message_edit(&last, Rc::new(submit));
            }
        }
        self.empty_the_field();
    }

    fn submit(self) {
        if !account_owns_active_view(self.draft_owner.as_deref()) {
            return;
        }
        let handle = self.handle.get();
        let untrimmed = match &handle {
            Some(handle) => drop_trailing_empty_blockquote_lines(&handle.projection().wire, DEFAULT_COMPOSER_MARKDOWN_FLAGS),
            None => self.segment_manager.with(|manager| manager.display_to_actual(&self.value.get())),
        };
        let command = if self.commands_enabled { resolve_lexical_message_command(handle.as_ref()) } else { Resolution::NoCommand };
        let actual = untrimmed.trim();
        let source: Str = actual.text().into();
        let replace = parse_replace_command(&untrimmed.text()).filter(|_| self.commands_enabled);
        let channel = channels().get_channel(self.channel_id);
        if self.commands_enabled && self.attachment_count == 0 && !self.has_pending_sticker {
            let reaction = parse_reaction_shorthand(&actual, channel.as_deref(), self.guild_id);
            let target = reaction.is_some().then(|| get_reaction_shorthand_target_id(self.channel_id)).flatten();
            if let (Some(reaction), Some(target)) = (reaction, target) {
                reaction_commands::add_reaction(self.channel_id, target, &reaction);
                self.empty_the_field();
                message_commands::stop_reply(self.channel_id);
                return;
            }
        }
        if should_block_submission_for_slowmode(self.is_slowmode_active, &command, replace.is_some()) {
            return;
        }
        let command = match command {
            Resolution::InvalidCommand => return,
            Resolution::NoCommand => None,
            Resolution::ValidCommand(command) => Some(command),
        };
        let resolved = self.resolve_typed_emojis(&actual);
        if !can_submit_message(&resolved, self.attachment_count > 0 || self.has_pending_sticker) {
            return;
        }
        if let Some(replace) = replace {
            return self.replace_in_last_message(&replace);
        }
        let wrapped = |mark: &str, content: &Str| Str::from(format!("{mark}{}{mark}", self.resolve_typed_emojis(&(&**content).into())));
        let (content, tts) = match command {
            Some(ParsedCommand::Me { content }) => (wrapped("_", &content), false),
            Some(ParsedCommand::Spoiler { content }) => (wrapped("||", &content), false),
            Some(ParsedCommand::Tts { content }) if accessibility().enable_tts_command() => (wrapped("", &content), true),
            None | Some(ParsedCommand::Tts { .. }) => {
                return view::spawn(async move {
                    self.check_and_send(resolved, &source, false).await;
                });
            }
            Some(command) => return view::spawn(self.run_command(command)),
        };
        // As in the source: after the question about a command's text comes one about the field as it stands, and that is
        // what is sent then.
        view::spawn(async move {
            if self.check_and_send(content, &source, tts).await {
                self.check_and_send(resolved, &source, false).await;
            }
        });
    }
}

pub fn use_textarea_submit(options: TextareaSubmit) -> Callback<()> {
    use_latest(move |(): ()| rx::untracked(|| options.clone().submit()))
}
