// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/AutocompleteTypes.ts and
// features/messaging/utils/AutocompleteMediaOptions.ts

use crate::hooks::use_commands::Command;
use base::wire::FavoriteMeme;
use editor::composer::autocomplete_trigger_policy::TriggerType;
use editor::composer::composer_typeahead_plugin::get_autocomplete_option_id;
use editor::composer::special_mentions::SpecialMentionKind;
use state::emoji::emoji_types::FlatEmoji;
use state::expressions::gif_commands::Gif;
use state::expressions::guild_sticker::GuildSticker;
use state::guild::guild_role::GuildRole;
use state::member::guild_member::GuildMember;
use state::{Channel, User};
use std::rc::Rc;
use view::prelude::*;

#[derive(Clone)]
pub enum AutocompleteOption {
    Member(Rc<GuildMember>),
    User(Rc<User>),
    Role(Rc<GuildRole>),
    SpecialMention(SpecialMentionKind),
    Channel(Rc<Channel>),
    /// The page of roles people give themselves, with its name.
    RolesNavigation(Str),
    Emoji(Rc<FlatEmoji>),
    Command(Rc<Command>),
    Meme(Rc<FavoriteMeme>),
    Gif(Rc<Gif>),
    Sticker(Rc<GuildSticker>),
    CommandChoice { name: Str, value: Str },
    CommandOptionalAdd { name: Str, description: Str },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutocompleteType {
    Mention,
    Channel,
    Emoji,
    Command,
    Meme,
    Gif,
    Sticker,
    CommandChoice,
    CommandOptionalAdd,
}

/// `isAutocompleteMediaOption`
pub fn is_media_option(option: &AutocompleteOption) -> bool {
    matches!(option, AutocompleteOption::Meme(_) | AutocompleteOption::Gif(_) | AutocompleteOption::Sticker(_))
}

/// `isAutocompleteMediaTrigger`
pub fn is_media_trigger(trigger: TriggerType) -> bool {
    matches!(trigger, TriggerType::Meme | TriggerType::Gif | TriggerType::Sticker)
}

/// `AutocompleteListProps`: what every list of suggestions is drawn with. A row is known by its place in `options`.
#[derive(Clone)]
pub struct AutocompleteList {
    pub options: Rc<Vec<AutocompleteOption>>,
    pub on_select: Callback<usize>,
    pub keyboard_focus_index: usize,
    pub hover_index: Option<usize>,
    pub on_mouse_enter: Callback<usize>,
    pub on_mouse_leave: Callback,
    pub rows: Ref<Vec<Option<HtmlElement>>>,
    pub listbox_id: Str,
}

impl AutocompleteList {
    pub fn option_id(&self, index: usize) -> Str {
        get_autocomplete_option_id(&self.listbox_id, index).into()
    }
    pub fn is_active(&self, index: usize) -> bool {
        index == self.keyboard_focus_index || Some(index) == self.hover_index
    }
    /// `ref={list.row(index)}`
    pub fn row(&self, index: usize) -> Callback<Option<web::Element>> {
        let rows = self.rows;
        Callback::new(move |element: Option<web::Element>| {
            rows.update(|rows| {
                if rows.len() <= index {
                    rows.resize(index + 1, None);
                }
                rows[index] = element.map(JsCast::unchecked_into);
            });
        })
    }
}
