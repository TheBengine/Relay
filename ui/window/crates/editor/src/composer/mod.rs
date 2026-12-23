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
pub mod composer_insert_payload;
pub mod composer_typeahead_trigger;
mod cut;
pub mod guild_navigation_mentions;
mod markdown_paint;
pub mod markdown_spans;
pub mod parser;
pub mod reaction_shorthand_utils;
pub mod silent_message_prefix;
pub mod slash_command_options;
pub mod slash_command_utils;
pub mod slash_slot_autocomplete_query;
pub mod slash_slot_persistence;
pub mod slash_slot_validation;
pub mod special_mentions;
pub mod textarea_segment_manager;
pub mod typed_emoji_match;
mod unicode_tables;
