// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/useLexicalAutocomplete.ts

use super::autocomplete_menus::{base_options, optional_options, payload_of, slot_options, slot_type, Asked};
use super::use_autocomplete_gif_search::use_autocomplete_gif_search;
use super::use_autocomplete_member_search::use_guild_member_autocomplete_search;
use crate::components::autocomplete::Autocomplete;
use crate::components::autocomplete_types::{is_media_option, is_media_trigger, AutocompleteOption, AutocompleteType};
use crate::hooks::use_commands::{create_composer_command_replacement, CommandKind};
use crate::utils::reaction_shorthand_utils::{get_reaction_shortcode_name, get_reaction_shorthand_target_id};
use base::wire::{Field, ReactionEmoji};
use base::Permissions;
use editor::composer::autocomplete_trigger_policy::{is_autocomplete_trigger_allowed, TriggerType};
use editor::composer::composer_autocomplete_insertion::get_composer_autocomplete_replacement_start;
use editor::composer::composer_handle::{ComposerHandle, ComposerSelectionRange};
use editor::composer::composer_offsets::ComposerInsertSpacing;
use editor::composer::composer_insert_payload::ComposerInsertPayload;
use editor::composer::composer_insertion::{apply_composer_replacement, ComposerReplacementLimit};
use editor::composer::composer_typeahead_plugin::{ComposerSuggestions, SuggestionList, SuggestionMenu};
use editor::composer::slash_command_utils::detect_autocomplete_trigger;
use editor::composer::slash_slot_autocomplete_query::{normalize_slot_autocomplete_query, SlashSlotAutocompleteContext};
use editor::composer::slash_slot_validation::SlashSlotType;
use editor::composer::slash_slots::SlashOptionalContext;
use editor::composer::special_mentions::{are_special_mentions_allowed, has_open_code_before, SpecialMentionChannel};
use editor::core::wide::Wide;
use state::component_bus::{
    EMOJI_PICKER_RERENDER, FAVORITE_MEME_SELECT, GIF_SELECT, STICKER_PICKER_RERENDER, STICKER_SELECT,
};
use state::emoji::emoji_types::FlatEmoji;
use state::expressions::skin_tone_utils::get_skin_toned_surrogate;
use state::messaging::{highlight_commands, message_commands, reaction_commands};
use state::{component_bus as bus, permission, Channel};
use std::rc::Rc;
use view::prelude::*;

#[derive(Clone)]
pub struct LexicalAutocomplete {
    pub channel: Option<Rc<Channel>>,
    pub handle: Ref<Option<ComposerHandle>>,
    /// What the suggestions stand above.
    pub reference: ElementRef,
    pub enabled: bool,
    /// `None`: all.
    pub allowed_triggers: Option<&'static [TriggerType]>,
    pub allow_media_options: bool,
    pub allow_special_mentions: bool,
    pub max_actual_length: Option<i32>,
    pub on_exceed_max_length: Option<Callback<()>>,
}

pub struct AutocompleteResult {
    /// For the field.
    pub suggestions: ComposerSuggestions,
    pub on_cursor_move: Callback,
    pub special_mentions_allowed: bool,
    pub is_attached: bool,
}

/// `toReactionEmoji`
fn to_reaction_emoji(emoji: &FlatEmoji) -> ReactionEmoji {
    match emoji.id {
        Some(id) => ReactionEmoji {
            id: Field::Is(id),
            name: emoji.unique_name.clone(),
            animated: Field::Is(emoji.animated),
            ..Default::default()
        },
        None => ReactionEmoji { name: get_skin_toned_surrogate(emoji).into(), ..Default::default() },
    }
}

fn is_member_search_trigger(trigger: TriggerType) -> bool {
    matches!(trigger, TriggerType::Mention | TriggerType::CommandArgMention | TriggerType::CommandArg)
}

pub fn use_lexical_autocomplete(asked: LexicalAutocomplete) -> AutocompleteResult {
    let LexicalAutocomplete { channel, handle, allowed_triggers, allow_media_options, allow_special_mentions, .. } = asked.clone();
    let listbox_id = use_id();
    let text_up_to_cursor = use_state(Wide::default);
    let slot = use_state(|| None::<SlashSlotAutocompleteContext>);
    let optional = use_state(|| None::<SlashOptionalContext>);
    let expression_version = use_state(|| 0u32);
    let on_cursor_move = use_callback((), move |(): ()| {
        let (text, next_slot, next_optional) = match handle.get() {
            Some(handle) => {
                (handle.text_up_to_cursor(), handle.active_slot_autocomplete_context(), handle.active_optional_context())
            }
            None => Default::default(),
        };
        rx::batch(|| {
            text_up_to_cursor.set(text);
            slot.set(next_slot);
            optional.set(next_optional);
        });
    });
    use_layout_effect((), with!((on_cursor_move) move || on_cursor_move.call(())));
    use_effect((), move || {
        let again = move |()| expression_version.update(|version| *version = version.wrapping_add(1));
        let heard = (EMOJI_PICKER_RERENDER.subscribe(again), STICKER_PICKER_RERENDER.subscribe(again));
        move || drop(heard)
    });

    let text = text_up_to_cursor.get();
    let trigger = use_memo((text.clone(), channel.is_some()), || {
        let is_allowed = |kind: TriggerType| {
            (channel.is_some() || kind == TriggerType::Emoji)
                && is_autocomplete_trigger_allowed(kind, allowed_triggers)
                && (allow_media_options || !is_media_trigger(kind))
        };
        detect_autocomplete_trigger(&text).filter(|trigger| is_allowed(trigger.trigger_type))
    });
    let has_open_code = use_memo(text.clone(), || has_open_code_before(&text, text.len()));
    let guild_id = channel.as_ref().and_then(|channel| channel.guild_id);
    let trigger_type = trigger.as_ref().map(|trigger| trigger.trigger_type);
    let member_query = trigger.as_ref().filter(|trigger| is_member_search_trigger(trigger.trigger_type));
    let members = use_guild_member_autocomplete_search(guild_id, member_query.map(|trigger| trigger.matched_text.text().into()));
    let gif_query = trigger.as_ref().filter(|trigger| trigger.trigger_type == TriggerType::Gif);
    let gifs = use_autocomplete_gif_search(gif_query.map(|trigger| trigger.matched_text.trim().text().into()));
    let slot_context = slot.get();
    let slot_query = slot_context.as_ref().filter(|slot| slot.option_type == SlashSlotType::User);
    let slot_members =
        use_guild_member_autocomplete_search(guild_id, slot_query.map(|slot| normalize_slot_autocomplete_query(slot).text().into()));

    let can_mention_everyone = allow_special_mentions
        && channel.as_ref().is_some_and(|channel| permission().can(Permissions::MENTION_EVERYONE, channel));
    let special_channel =
        channel.as_ref().map(|channel| SpecialMentionChannel { in_guild: channel.guild_id.is_some(), is_group_dm: channel.is_group_dm() });
    let special_mentions_allowed =
        are_special_mentions_allowed(special_channel, Some(allow_special_mentions), allowed_triggers, can_mention_everyone);
    let permission_version = permission().version();
    let known = (
        channel.clone(),
        (trigger.clone(), has_open_code),
        (Kept(members.clone()), Kept(gifs.clone())),
        (expression_version.get(), permission_version),
        (can_mention_everyone, special_mentions_allowed),
    );
    let base = use_memo(known, || {
        let Some(trigger) = trigger.as_ref().filter(|_| !has_open_code) else { return (AutocompleteType::Mention, Rc::default()) };
        let asked = Asked {
            channel: channel.as_deref(),
            trigger,
            members: &members,
            gifs: &gifs,
            with_media: allow_media_options,
            can_mention_everyone,
            special_mentions_allowed,
        };
        let (kind, mut options) = base_options(&asked);
        options.retain(|option| allow_media_options || !is_media_option(option));
        (kind, Rc::new(options))
    });
    let highlighted = match (trigger_type, base.1.first()) {
        (Some(TriggerType::Channel), Some(AutocompleteOption::Channel(channel))) => Some(channel.id),
        _ => None,
    };
    use_effect((highlighted, Kept(base.1.clone())), move || {
        match highlighted {
            Some(channel) => highlight_commands::highlight_channel(channel),
            None => highlight_commands::clear_channel_highlight(),
        }
        highlight_commands::clear_channel_highlight
    });

    let optional_context = optional.get();
    let for_slot = use_memo((slot_context.clone(), channel.clone(), Kept(slot_members.clone()), permission_version), || {
        slot_context.as_ref().map(|slot| (slot_type(slot), Rc::new(slot_options(slot, channel.as_deref(), &slot_members))))
    });
    let for_optional = use_memo(optional_context.clone(), || {
        optional_context.as_ref().map(|asked| (AutocompleteType::CommandOptionalAdd, Rc::new(optional_options(asked))))
    });
    let in_slot = for_slot.or(for_optional);
    let slot_menu_active = in_slot.is_some();
    let (kind, options) = in_slot.unwrap_or(base);
    let is_attached = !options.is_empty();

    let on_select = use_latest(with!((asked, options) move |index: usize| {
        if let Some(option) = options.get(index) {
            rx::untracked(|| select(&asked, slot.get(), option));
        }
    }));
    let reference = asked.reference;
    let menu = with!((options, listbox_id) move |menu: SuggestionMenu| {
        let reference = reference.get().and_then(|element| element.dyn_into::<HtmlElement>().ok());
        jsx! {
            <Autocomplete kind={kind} options={options.clone()} menu={menu} reference_element={reference}
                listbox_id={listbox_id.clone()} />
        }
    });
    let suggestions = ComposerSuggestions {
        options: SuggestionList::new(options),
        enabled: asked.enabled,
        slot_menu_active,
        listbox_id,
        on_select,
        menu: Callback::new(menu),
    };
    AutocompleteResult { suggestions, on_cursor_move, special_mentions_allowed, is_attached }
}

/// The same as long as it is the same object.
#[derive(Clone)]
struct Kept<T>(Rc<T>);
impl<T> PartialEq for Kept<T> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// `handleSelect`
fn select(asked: &LexicalAutocomplete, slot: Option<SlashSlotAutocompleteContext>, option: &AutocompleteOption) {
    let channel = asked.channel.as_deref();
    if !asked.allow_media_options && is_media_option(option) {
        return;
    }
    let Some(handle) = asked.handle.get() else { return };
    if let Some(slot) = slot {
        let fits = matches!(
            (slot.option_type, option),
            (SlashSlotType::User, AutocompleteOption::Member(_) | AutocompleteOption::User(_))
                | (SlashSlotType::Channel, AutocompleteOption::Channel(_))
                | (SlashSlotType::Role, AutocompleteOption::Role(_))
        );
        if let Some(payload) = fits.then(|| payload_of(option, channel)).flatten() {
            return handle.apply_slot_payload(payload);
        }
    }
    match option {
        AutocompleteOption::CommandChoice { name, .. } => return handle.apply_slot_choice(name),
        AutocompleteOption::CommandOptionalAdd { name, .. } => return handle.apply_optional_choice(name),
        AutocompleteOption::Meme(meme) => {
            FAVORITE_MEME_SELECT.dispatch(bus::FavoriteMemeSelect { meme: meme.clone(), auto_send: true });
            return handle.clear();
        }
        AutocompleteOption::Gif(gif) => {
            GIF_SELECT.dispatch(bus::GifSelect { gif: gif.clone(), auto_send: true });
            return handle.clear();
        }
        AutocompleteOption::Sticker(sticker) => {
            STICKER_SELECT.dispatch(sticker.clone());
            return handle.clear();
        }
        _ => {}
    }
    let text = handle.text_up_to_cursor();
    let Some(trigger) = detect_autocomplete_trigger(&text) else { return };
    let start = get_composer_autocomplete_replacement_start(&text, &trigger);
    let place = ComposerSelectionRange { start, end: text.len() };
    let on_exceed = || {
        if let Some(told) = &asked.on_exceed_max_length {
            told.call(());
        }
    };
    let limit = ComposerReplacementLimit { max_wire_length: asked.max_actual_length, on_exceed_max_length: Some(&on_exceed) };
    match option {
        AutocompleteOption::Emoji(emoji) if trigger.trigger_type == TriggerType::EmojiReaction => {
            if let Some((channel, target)) = channel.and_then(|channel| Some((channel, get_reaction_shorthand_target_id(channel.id)?))) {
                reaction_commands::add_reaction(channel.id, target, &to_reaction_emoji(emoji));
                message_commands::stop_reply(channel.id);
                return handle.clear();
            }
            let text = format!("+:{}:", get_reaction_shortcode_name(emoji)).into();
            let spacing = ComposerInsertSpacing { leading: None, trailing: Some(true) };
            apply_composer_replacement(&handle, Some(place), ComposerInsertPayload::Text { text }, spacing, &limit);
        }
        AutocompleteOption::Command(command) => {
            let display = handle.projection().display;
            let (start, end, text) = create_composer_command_replacement(&display, &text, start, command);
            match &command.kind {
                CommandKind::Action { options, .. } if !options.is_empty() => {
                    handle.insert_slash_command(&command.name, options.clone(), start, end);
                }
                _ => handle.replace_range(start, end, ComposerInsertPayload::Text { text }, ComposerInsertSpacing::default()),
            }
        }
        _ => {
            let Some(payload) = payload_of(option, channel) else { return };
            if apply_composer_replacement(&handle, Some(place), payload, ComposerInsertSpacing::default(), &limit) {
                highlight_commands::clear_channel_highlight();
            }
        }
    }
}
