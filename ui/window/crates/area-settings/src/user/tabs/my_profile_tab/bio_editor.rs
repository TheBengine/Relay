// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/my_profile_tab/BioEditor.tsx
// and lexical/composer/LexicalRichInput.tsx

use super::bio_text::{insert_emoji, markdown_to_segments};
use crate::user::tabs::said;
use base::tr;
use css::{BioEditor as styles, FormInput as form_styles, FormSurface as surface_styles, LexicalMessageComposer as composer_styles};
use editor::composer::composer_handle::ComposerHandle;
use editor::composer::composer_serialization::ComposerProjection;
use editor::composer::lexical_composer_input::LexicalComposerInput;
use editor::core::wide::Wide;
use icons::{SmileyIcon, Weight};
use markdown_ast::{flags_for, MarkdownContext};
use state::emoji::emoji_types::FlatEmoji;
use state::slots::{EmojiPick, EMOJI_PICKER};
use std::rc::Rc;
use ui::character_counter::CharacterCounter;
use ui::dialogs::alerts::show_generic_error_modal;
use ui_base::floating::Placement;
use ui_base::focus_ring::FocusRing;
use ui_base::popover::{Popout, PopoutAnimation, PopoutRender};
use ui_base::theme::rem_from_px;
use view::prelude::*;

const SURFACE_INTERACTIVE: &str = "[data-channel-textarea], button, a, input, textarea, select, [role=\"button\"]";

pub fn bio_flags() -> u32 {
    flags_for(MarkdownContext::RestrictedUserBio)
}

/// `hydration`: another number shows `initial_value` instead of what is there. Both callbacks get the text as it is saved.
#[component]
pub fn BioEditor(
    initial_value: Str,
    hydration: u32,
    on_change: Callback<Wide>,
    on_hydrated: Callback<Wide>,
    placeholder: Str,
    actual_length: i32,
    actual_max_length: i32,
    disabled: bool,
    error_message: Option<Str>,
) -> Node {
    let editable_id = use_id();
    let label_id = Str::from(format!("{editable_id}-label"));
    let description_id = Str::from(format!("{editable_id}-description"));
    let error_id = Str::from(format!("{editable_id}-error"));
    let wrapper = use_ref(|| None::<HtmlElement>);
    let editable = use_ref(|| None::<HtmlElement>);
    let field = use_ref(|| None::<ComposerHandle>);
    let is_picking = use_state(|| false);
    use_effect(hydration, move || {
        let found = wrapper.get().and_then(|wrapper| wrapper.query_selector("[data-channel-textarea]").ok().flatten());
        editable.set(found.map(|element| element.unchecked_into()));
    });
    let focus = move || {
        if let Some(field) = field.get() {
            field.focus();
        }
    };
    let select_emoji = Callback::new(move |(emoji, shift): (Rc<FlatEmoji>, bool)| {
        let Some(field) = field.get() else { return false };
        let taken = insert_emoji(&field, &emoji, actual_max_length);
        if !taken {
            show_generic_error_modal(Some(tr!("About me is too long")), tr!("Shorten your about me and try again."));
        } else if !shift {
            is_picking.set(false);
        }
        taken
    });
    let picker = Callback::new(move |PopoutRender { on_close, .. }: PopoutRender| {
        let (select, close) = (select_emoji.clone(), on_close.clone());
        let on_select = Callback::new(move |(emoji, shift): (Rc<FlatEmoji>, bool)| {
            let taken = select.call((emoji, shift));
            if taken && !shift {
                close.run();
            }
            taken
        });
        EMOJI_PICKER.call(EmojiPick { channel: None, for_reaction: false, on_select, on_close })
    });
    let (value, segments) = use_memo((initial_value.clone(), hydration), || markdown_to_segments(&initial_value, bio_flags()));
    let error = error_message.filter(|error| !error.is_empty());
    let described_by = match &error {
        Some(_) => Str::from(format!("{description_id} {error_id}")),
        None => description_id.clone(),
    };
    let surface = if error.is_some() { form_styles::error } else { form_styles::focusable };
    jsx! {
        <div className="flx-element" data-flx="user.my-profile-tab.bio-editor.flx-element">
            <fieldset className={form_styles::fieldset} data-flx="user.my-profile-tab.bio-editor.fieldset">
                <div className={form_styles::labelContainer} data-flx="user.my-profile-tab.bio-editor.div">
                    <label id={label_id.clone()} htmlFor={editable_id.clone()} className={form_styles::label}
                        onPointerDown={move |e: PointerEvent| if !disabled { e.prevent_default(); focus(); }}
                        data-flx="user.my-profile-tab.bio-editor.label.prevent-default">
                        {tr!("About me")}
                    </label>
                </div>
                <div className={form_styles::inputGroup} data-flx="user.my-profile-tab.bio-editor.div--2">
                    <FocusRing within ringTarget={wrapper} focusTarget={wrapper} offset={-2.0} enabled={!disabled}
                        data-flx="user.my-profile-tab.bio-editor.focus-ring--2">
                        <div ref={wrapper} className={cx![form_styles::textareaWrapper, surface_styles::surface, surface]}
                            onPointerDown={move |e: PointerEvent| {
                                let is_own = e.target().and_then(|on| on.dyn_into::<web::Element>().ok()).is_some_and(|on| matches!(on.closest(SURFACE_INTERACTIVE), Ok(Some(_))));
                                if !disabled && !is_own {
                                    e.prevent_default();
                                    focus();
                                }
                            }}
                            data-flx="user.my-profile-tab.bio-editor.div.prevent-default">
                            <flx-lexical-rich-input key={hydration}
                                className={cx!["flx-element", composer_styles::richInputHost, composer_styles::formSize, styles::editor]}
                                data-flx="lexical.composer.lexical-rich-input.flx-lexical-rich-input">
                                <LexicalComposerInput placeholder={placeholder} disabled={disabled} id={editable_id}
                                    ariaLabelledBy={label_id} ariaDescribedBy={described_by}
                                    ariaErrorMessage={error.as_ref().map(|_| error_id.clone())}
                                    ariaInvalid={if error.is_some() { "true" } else { "false" }}
                                    handleRef={field} initialValue={value} initialSegments={segments}
                                    markdownParserFlags={bio_flags()} maxWireLength={actual_max_length}
                                    submitOnEnter={false} onArrowUp={|()| false} onCursorMove={|()| ()}
                                    onChange={move |now: ComposerProjection| on_change.call(now.wire)} onHydrated={on_hydrated} />
                            </flx-lexical-rich-input>
                            <div className={form_styles::textareaActions} data-flx="user.my-profile-tab.bio-editor.div--3">
                                <Popout position={Placement::BOTTOM_END} animationType={PopoutAnimation::None} offsetMainAxis={8.0}
                                    offsetCrossAxis={0.0} onOpen={move || is_picking.set(true)} onClose={move || is_picking.set(false)}
                                    returnFocusRef={ElementRef::from(editable)} render={picker} data-flx="user.my-profile-tab.bio-editor.popout">
                                    <FocusRing offset={-2.0} enabled={!disabled} data-flx="user.my-profile-tab.bio-editor.focus-ring">
                                        <button type="button" disabled={disabled} aria-label={tr!("Open emoji picker")} aria-haspopup="dialog"
                                            className={cx![styles::emojiButton, (is_picking.get(), styles::emojiButtonActive)]}
                                            aria-expanded={is_picking.get()} data-flx="user.my-profile-tab.bio-editor.emoji-button">
                                            <SmileyIcon size={rem_from_px(20.0)} weight={Weight::Fill} data-flx="user.my-profile-tab.bio-editor.smiley-icon--2" />
                                        </button>
                                    </FocusRing>
                                </Popout>
                                <div className={styles::characterCountContainer} data-flx="user.my-profile-tab.bio-editor.character-count-container">
                                    <CharacterCounter currentLength={i64::from(actual_length)} maxLength={i64::from(actual_max_length)} />
                                </div>
                            </div>
                        </div>
                    </FocusRing>
                    {error.map(|error| jsx! {
                        <span id={error_id} className={form_styles::errorText} data-flx="user.my-profile-tab.bio-editor.span">{error}</span>
                    })}
                </div>
            </fieldset>
            <div id={description_id} className={styles::description} data-flx="user.my-profile-tab.bio-editor.description">
                {said("You can use links, emoji, and Markdown.")}
            </div>
        </div>
    }
}
