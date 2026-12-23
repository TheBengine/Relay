// SPDX-License-Identifier: AGPL-3.0-or-later

/// An enum for a union of strings in the source.
macro_rules! named {
    ($(#[$meta:meta])* pub enum $name:ident { $($variant:ident = $text:literal,)+ }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $name {
            $($variant,)+
        }

        impl $name {
            pub fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $text,)+
                }
            }

            pub fn parse(text: &str) -> Option<Self> {
                match text {
                    $($text => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }
    };
}

pub mod autocomplete_trigger_policy;
pub mod blockquote_lines;
mod blockquote_paste;
pub mod code_block_indent;
pub mod code_block_wrap;
pub mod command_option;
pub mod composer_autocomplete_insertion;
pub mod composer_blockquote;
mod composer_blockquote_nodes;
pub mod composer_clipboard;
pub mod composer_code_indent;
pub mod composer_emoji_shortcode;
pub mod composer_enter;
pub mod composer_handle;
pub mod composer_history;
pub mod composer_ime;
pub mod composer_insert_payload;
mod composer_input_pointer;
pub mod composer_insertion;
pub mod composer_line_boundary;
pub mod composer_link_paste;
pub mod composer_markdown_highlight;
pub mod composer_markdown_shortcuts;
pub mod composer_offsets;
pub mod composer_plain_text;
pub mod composer_serialization;
pub mod composer_soft_wrap_deletion;
pub mod composer_special_mention;
pub mod composer_typeahead_modifier_guard;
pub mod composer_typeahead_plugin;
pub mod composer_typeahead_trigger;
mod composer_wrap;
mod cut;
pub mod guild_navigation_mentions;
pub mod lexical_composer_input;
mod markdown_paint;
pub mod markdown_spans;
pub mod nodes;
pub mod parser;
pub mod reaction_shorthand_utils;
pub mod selection_formatting_toolbar;
pub mod silent_message_prefix;
pub mod slash_command_options;
pub mod slash_command_utils;
pub mod slash_slot_autocomplete_plugin;
pub mod slash_slot_autocomplete_query;
pub mod slash_slot_focus;
pub mod slash_slot_persistence;
pub mod slash_slot_plugin;
pub mod slash_slot_validation;
pub mod slash_slots;
pub mod special_mentions;
pub mod textarea_segment_manager;
pub mod typed_emoji_match;
mod unicode_tables;
