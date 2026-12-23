// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/modals/ForwardModal.tsx

use super::message_character_counter::MessageCharacterCounter;
use crate::lexical::lexical_rich_input::LexicalRichInput;
use editor::composer::blockquote_lines::drop_trailing_empty_blockquote_lines;
use editor::composer::composer_serialization::ComposerProjection;
use editor::composer::markdown_spans::DEFAULT_COMPOSER_MARKDOWN_FLAGS;
use state::slots;
use view::prelude::*;

/// For [`slots::COMMENT_INPUT`].
#[component]
pub fn CommentInput(asked: slots::CommentInput) -> Node {
    let length = use_state(|| 0i64);
    let on_change = asked.on_change;
    let change = move |now: ComposerProjection| {
        let wire = drop_trailing_empty_blockquote_lines(&now.wire, DEFAULT_COMPOSER_MARKDOWN_FLAGS);
        length.set(wire.len() as i64);
        on_change.call(wire.text().into());
    };
    jsx! {
        <>
            <LexicalRichInput
                rich_input_ref={asked.handle}
                class_name={asked.class_name}
                channel={asked.channel}
                disabled={asked.disabled}
                submit_on_enter={true}
                form_size={true}
                autocomplete_anchor={asked.autocomplete_anchor}
                max_length={asked.max_length}
                on_exceed_max_length={asked.on_exceed_max_length}
                aria_label={asked.aria_label}
                aria_described_by={asked.aria_described_by}
                placeholder={asked.placeholder}
                on_change={change}
                on_submit={asked.on_submit}
            />
            <MessageCharacterCounter current_length={length.get()} max_length={i64::from(asked.max_length)} />
        </>
    }
}
