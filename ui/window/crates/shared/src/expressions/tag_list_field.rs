// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/components/modals/TagListField.tsx

use base::tr;
use css::TagListField as styles;
use ui::components::form::Input;
use ui::Button;
use ui_base::focus_ring::{FocusRing, Offset};
use view::prelude::*;

const MAX_TAG_LENGTH: usize = 30;

#[component]
pub fn TagListField(tags: Vec<Str>, on_change: Callback<Vec<Str>>, limit: usize, disabled: bool) -> Node {
    let tag_input = use_state(Str::default);
    let is_full = tags.len() >= limit;
    let add = Callback::new(with!((tags, on_change) move |()| {
        let tag = untracked(|| tag_input.get().trim().to_owned());
        let fits = !tag.is_empty() && tag.encode_utf16().count() <= MAX_TAG_LENGTH && !is_full;
        if fits && !tags.iter().any(|known| *known == *tag) {
            on_change.call(tags.iter().cloned().chain([tag.into()]).collect());
            tag_input.set(Str::default());
        }
    }));
    let key_down = with!((add) move |event: KeyboardEvent| {
        if !event.is_composing() && event.key() == "Enter" {
            event.prevent_default();
            add.run();
        }
    });
    let shown = tags.iter().cloned().map(|tag| {
        let remove = with!((tags, tag, on_change) move || {
            on_change.call(tags.iter().filter(|known| **known != tag).cloned().collect());
        });
        jsx! {
            <div key={tag.clone()} className={styles::tag} data-flx="expressions.sticker-form.sticker-form-fields.tag">
                <span data-flx="expressions.sticker-form.sticker-form-fields.span">{tag.clone()}</span>
                {(!disabled).then(|| jsx! {
                    <FocusRing offset={Offset::all(-2.0)}>
                        <button type="button" onClick={remove} className={styles::tagRemoveButton}
                            data-flx="expressions.sticker-form.sticker-form-fields.tag-remove-button.remove-tag">"×"</button>
                    </FocusRing>
                })}
            </div>
        }
    });
    let shown: Vec<Node> = shown.collect();
    let term = tag_input.get();
    let cannot_add = term.trim().is_empty() || is_full || disabled;
    jsx! {
        <div className={styles::tagsContainer} data-flx="expressions.sticker-form.sticker-form-fields.tags-container">
            <div className={styles::tagsHeader} data-flx="expressions.sticker-form.sticker-form-fields.tags-header">
                <span className={styles::tagsLabel} data-flx="expressions.sticker-form.sticker-form-fields.tags-label">
                    {tr!("Tags ({tagCount}/{tagLimit})", tagCount = tags.len(), tagLimit = limit)}
                </span>
            </div>
            <div className={styles::tagInputRow} data-flx="expressions.sticker-form.sticker-form-fields.tag-input-row">
                <Input type="text" value={term} onChange={move |event: AnyEvent| tag_input.set(event.value().into())}
                    onKeyDown={key_down} placeholder={tr!("Add a tag")} maxLength={MAX_TAG_LENGTH as i32}
                    disabled={is_full || disabled} data-flx="expressions.sticker-form.sticker-form-fields.input.text--3" />
                <Button onClick={add} disabled={cannot_add} fitContent
                    data-flx="expressions.sticker-form.sticker-form-fields.button.add-tag">{tr!("Add")}</Button>
            </div>
            {(!shown.is_empty()).then(|| jsx! {
                <div className={styles::tagsList} data-flx="expressions.sticker-form.sticker-form-fields.tags-list">{shown}</div>
            })}
        </div>
    }
}
