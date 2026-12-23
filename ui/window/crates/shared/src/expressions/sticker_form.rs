// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/components/modals/sticker_form/{StickerFormFields,StickerPreview}.tsx

use super::tag_list_field::TagListField;
use base::tr;
use css::StickerPreview as styles;
use ui::components::form::{FormHandle, Input, Rules, SetValue};
use ui::field;
use ui::i18n::Trans;
use view::prelude::*;

const STICKER_TAG_LIMIT: usize = 10;

/// What the windows for a new sticker and for a known one ask.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StickerInputs {
    pub name: String,
    pub description: String,
    pub tags: Vec<Str>,
}

pub const STICKER_FIELDS: &[&str] = &["name", "description", "tags"];

/// `name_only`: Relay communities keep only a sticker's name.
#[component]
pub fn StickerFormFields(form: FormHandle<StickerInputs>, disabled: bool, name_only: bool) -> Node {
    let tags = use_state(|| form.values().tags);
    use_effect(tags.get(), move || form.set_value(field!(tags), tags.get(), SetValue::DIRTY));
    let name = Rules::new()
        .required(tr!("Name is required"))
        .min_length(2, tr!("Name must be at least 2 characters"))
        .max_length(30, tr!("Name must be 30 characters or fewer"));
    let more = (!name_only).then(|| {
        let description = Rules::new().max_length(500, tr!("Description must be 500 characters or fewer"));
        jsx! {
            <>
                <Input data-flx="expressions.sticker-form.sticker-form-fields.input.text--2"
                    {..form.register(field!(description), description)} type="text" label={tr!("Description")}
                    placeholder={tr!("Describe the sticker")} maxLength={500} error={form.error("description")} disabled={disabled} />
                <TagListField tags={tags.get()} onChange={move |next| tags.set(next)} limit={STICKER_TAG_LIMIT} disabled={disabled} />
            </>
        }
    });
    jsx! {
        <>
            <Input data-flx="expressions.sticker-form.sticker-form-fields.input.text" {..form.register(field!(name), name)}
                autoFocus={true} type="text" label={tr!("Name")} placeholder={tr!("My awesome sticker")} maxLength={30}
                error={form.error("name")} required={true} disabled={disabled} />
            {more}
        </>
    }
}

#[component]
pub fn StickerPreview(image_url: Str, alt_text: Str) -> Node {
    jsx! {
        <div className={styles::container} data-flx="expressions.sticker-form.sticker-preview.container">
            <div className={styles::title} data-flx="expressions.sticker-form.sticker-preview.title">
                <Trans>{tr!("Preview")}</Trans>
            </div>
            <div className={styles::previewContainer} data-flx="expressions.sticker-form.sticker-preview.preview-container">
                <div className={styles::previewItem} data-flx="expressions.sticker-form.sticker-preview.preview-item">
                    <div className={cx![styles::previewBox, styles::darkBackground]}
                        data-flx="expressions.sticker-form.sticker-preview.preview-box">
                        <img src={image_url.clone()} alt={tr!("{altText} (dark theme preview)", altText = alt_text.clone())}
                            className={styles::previewImage} data-flx="expressions.sticker-form.sticker-preview.preview-image" />
                    </div>
                    <span className={styles::label} data-flx="expressions.sticker-form.sticker-preview.label">
                        <Trans>{tr!("Dark")}</Trans>
                    </span>
                </div>
                <div className={styles::previewItem} data-flx="expressions.sticker-form.sticker-preview.preview-item--2">
                    <div className={cx![styles::previewBox, styles::lightBackground]}
                        data-flx="expressions.sticker-form.sticker-preview.preview-box--2">
                        <img src={image_url} alt={tr!("{altText} (light theme preview)", altText = alt_text)}
                            className={styles::previewImage} data-flx="expressions.sticker-form.sticker-preview.preview-image--2" />
                    </div>
                    <span className={styles::label} data-flx="expressions.sticker-form.sticker-preview.label--2">
                        <Trans>{tr!("Light")}</Trans>
                    </span>
                </div>
            </div>
        </div>
    }
}
