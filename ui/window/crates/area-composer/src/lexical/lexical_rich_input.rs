// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/LexicalRichInput.tsx

use crate::utils::typed_emoji_shortcode_utils::{create_composer_emoji_payload, resolve_typed_emoji_token};
use super::composer_pills::WithComposerPills;
use super::use_lexical_autocomplete::{use_lexical_autocomplete, LexicalAutocomplete};
use css::LexicalMessageComposer as styles;
use editor::composer::autocomplete_trigger_policy::TriggerType;
use editor::composer::composer_handle::ComposerHandle;
use editor::composer::composer_insertion::{insert_composer_emoji, ComposerReplacementLimit};
use editor::composer::composer_serialization::ComposerProjection;
use editor::composer::lexical_composer_input::LexicalComposerInput;
use editor::composer::textarea_segment_manager::MentionSegment;
use editor::core::wide::Wide;
use shared::controls::FLX;
use state::emoji::emoji_types::FlatEmoji;
use state::Channel;
use std::rc::Rc;
use view::prelude::*;

const SAFE_CHANNEL_TRIGGERS: &[TriggerType] = &[TriggerType::Emoji, TriggerType::Mention, TriggerType::Channel];
const SAFE_CONTEXT_FREE_TRIGGERS: &[TriggerType] = &[TriggerType::Emoji];

/// `LexicalRichInputHandle`
#[derive(Clone)]
pub struct LexicalRichInputHandle {
    pub focus: Callback<()>,
    /// Whether there was room for it.
    pub insert_emoji: Callback<Rc<FlatEmoji>, bool>,
}

/// A text field with the composer's emojis, mentions and suggestions, outside the composer.
#[component]
pub fn LexicalRichInput(
    #[default(Wide::default())] initial_value: Wide,
    #[default(Vec::new())] initial_segments: Vec<MentionSegment>,
    placeholder: Str,
    disabled: bool,
    channel: Option<Rc<Channel>>,
    /// `None`: emojis, and in a channel people and channels too.
    allowed_triggers: Option<&'static [TriggerType]>,
    #[default(true)] allow_special_mentions: bool,
    /// The suggestions stand above this instead of the field.
    autocomplete_anchor: Option<ElementRef>,
    #[default(true)] markdown: bool,
    markdown_parser_flags: Option<u32>,
    single_line: bool,
    form_size: bool,
    /// Nothing is put in that makes it longer.
    max_length: Option<i32>,
    /// `max_length` unless given; beyond it the text is marked.
    max_wire_length: Option<i32>,
    on_exceed_max_length: Option<Callback<()>>,
    class_name: Option<Str>,
    id: Option<Str>,
    aria_label: Option<Str>,
    aria_labelled_by: Option<Str>,
    aria_described_by: Option<Str>,
    aria_error_message: Option<Str>,
    aria_invalid: Option<Str>,
    rich_input_ref: Option<Ref<Option<LexicalRichInputHandle>>>,
    on_change: Option<Callback<ComposerProjection>>,
    on_hydrated: Option<Callback<Wide>>,
    on_submit: Option<Callback<()>>,
    submit_on_enter: Option<bool>,
    on_key_down: Option<Callback<KeyboardEvent>>,
    on_focus: Option<Callback<()>>,
    on_blur: Option<Callback<()>>,
) -> Node {
    let handle = use_ref(|| None::<ComposerHandle>);
    let host = use_ref(|| None::<HtmlElement>);
    let known_triggers = if channel.is_some() { SAFE_CHANNEL_TRIGGERS } else { SAFE_CONTEXT_FREE_TRIGGERS };
    let autocomplete = use_lexical_autocomplete(LexicalAutocomplete {
        channel: channel.clone(),
        handle,
        reference: autocomplete_anchor.unwrap_or_else(|| host.into()),
        enabled: !disabled,
        allowed_triggers: Some(allowed_triggers.unwrap_or(known_triggers)),
        allow_media_options: false,
        allow_special_mentions,
        max_actual_length: max_length,
        on_exceed_max_length: on_exceed_max_length.clone(),
    });
    let insert_emoji = use_latest(with!((on_exceed_max_length) move |picked: Rc<FlatEmoji>| {
        let on_exceed = || {
            if let Some(told) = &on_exceed_max_length {
                told.call(());
            }
        };
        let limit = ComposerReplacementLimit { max_wire_length: max_length, on_exceed_max_length: Some(&on_exceed) };
        handle.get().is_some_and(|handle| insert_composer_emoji(&handle, create_composer_emoji_payload(&picked), None, &limit))
    }));
    use_layout_effect((), move || {
        let focus = move |(): ()| {
            if let Some(handle) = handle.get() {
                handle.focus();
            }
        };
        let rich_input = rich_input_ref?;
        rich_input.set(Some(LexicalRichInputHandle { focus: Callback::new(focus), insert_emoji }));
        Some(move || rich_input.set(None))
    });
    let guild_id = channel.as_ref().and_then(|channel| channel.guild_id);
    let channel_id = channel.as_ref().map(|channel| channel.id);
    jsx! {
        <flx-lexical-rich-input ref={host} className={cx![FLX, styles::richInputHost, form_size.then_some(styles::formSize), class_name]}
            data-flx="lexical.composer.lexical-rich-input.flx-lexical-rich-input">
            <WithComposerPills guild_id={guild_id} channel_id={channel_id}>
                <LexicalComposerInput
                    placeholder={placeholder}
                    disabled={disabled}
                    id={id}
                    aria_label={aria_label}
                    aria_labelled_by={aria_labelled_by}
                    aria_described_by={aria_described_by}
                    aria_error_message={aria_error_message}
                    aria_invalid={aria_invalid}
                    handle_ref={handle}
                    initial_value={initial_value}
                    initial_segments={initial_segments}
                    markdown={markdown}
                    markdown_parser_flags={markdown_parser_flags}
                    max_wire_length={max_wire_length.or(max_length)}
                    emoji_shortcode_resolver={move |name: String| {
                        rx::untracked(|| resolve_typed_emoji_token(&name, channel.as_deref(), guild_id))
                    }}
                    submit_on_enter={submit_on_enter.unwrap_or(single_line)}
                    on_change={move |projection: ComposerProjection| {
                        if let Some(on_change) = &on_change {
                            on_change.call(projection);
                        }
                    }}
                    on_hydrated={on_hydrated}
                    on_cursor_move={autocomplete.on_cursor_move}
                    suggestions={autocomplete.suggestions}
                    special_mentions_allowed={autocomplete.special_mentions_allowed}
                    on_enter={on_submit}
                    on_arrow_up={Callback::<(), bool>::new(|()| false)}
                    on_key_down={on_key_down}
                    on_focus={on_focus}
                    on_blur={on_blur}
                />
            </WithComposerPills>
        </flx-lexical-rich-input>
    }
}
