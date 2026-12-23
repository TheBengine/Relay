// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/modals/channel_tabs/channel_overview_tab/ChannelOverviewTopicEditor.tsx
// and user/components/modals/tabs/my_profile_tab/BioEditor.tsx

use super::lexical_rich_input::{LexicalRichInput, LexicalRichInputHandle};
use crate::utils::markdown_to_segment_utils::convert_markdown_to_segments;
use editor::composer::blockquote_lines::drop_trailing_empty_blockquote_lines;
use editor::composer::composer_serialization::ComposerProjection;
use editor::core::wide::Wide;
use state::slots::{RichTextField, RichTextFieldHandle};
use view::prelude::*;

/// [`LexicalRichInput`] in a form of another area. Only the first `value` counts.
#[component]
pub fn RichTextFormField(field: RichTextField) -> Node {
    let flags = field.markdown_flags;
    let guild_id = field.channel.as_ref().and_then(|channel| channel.guild_id);
    let (value, segments) = use_memo((), || convert_markdown_to_segments(&Wide::from(field.value.as_str()), guild_id, Some(flags)));
    let input = use_ref(|| None::<LexicalRichInputHandle>);
    let own_field = field.field;
    use_layout_effect((), move || {
        own_field.set(input.get().map(|LexicalRichInputHandle { focus, insert_emoji }| RichTextFieldHandle { focus, insert_emoji }));
        move || own_field.set(None)
    });
    let saved = move |wire: &Wide| Str::from(drop_trailing_empty_blockquote_lines(wire, flags).text());
    let (on_change, on_hydrated) = (field.on_change, field.on_hydrated);
    jsx! {
        <LexicalRichInput
            initialValue={value} initialSegments={segments} placeholder={field.placeholder} channel={field.channel} disabled={field.disabled} autocompleteAnchor={field.anchor}
            markdownParserFlags={flags} formSize maxLength={field.max_length} onExceedMaxLength={field.on_exceed_max_length}
            className={field.class_name} id={field.id} ariaLabelledBy={field.labelled_by}
            ariaInvalid={if field.error_id.is_some() { "true" } else { "false" }}
            ariaErrorMessage={field.error_id} ariaDescribedBy={field.described_by} richInputRef={input}
            onChange={move |now: ComposerProjection| on_change.call(saved(&now.wire))}
            onHydrated={move |wire: Wide| on_hydrated.call(saved(&wire))} />
    }
}
