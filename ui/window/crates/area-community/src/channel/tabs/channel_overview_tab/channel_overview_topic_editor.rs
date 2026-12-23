// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/modals/channel_tabs/channel_overview_tab/ChannelOverviewTopicEditor.tsx

use super::shared::{FormInputs, MAX_TOPIC_LENGTH};
use base::text::utf16_len;
use base::tr;
use css::{ChannelOverviewTab as styles, FormInput as form_styles, FormSurface as surface_styles};
use icons::{SmileyIcon, Weight};
use state::emoji::emoji_types::FlatEmoji;
use markdown_ast::{flags_for, MarkdownContext};
use state::slots::{EmojiPick, RichTextField, RichTextFieldHandle, EMOJI_PICKER, RICH_TEXT_FIELD};
use state::Channel;
use std::rc::Rc;
use ui::character_counter::CharacterCounter;
use ui::components::form::{set_meaningful_form_value, FormHandle};
use ui::dialogs::alerts::show_generic_error_modal;
use ui::field;
use ui_base::floating::Placement;
use ui_base::focus_ring::FocusRing;
use ui_base::popover::{Popout, PopoutAnimation, PopoutRender};
use ui_base::theme::rem_from_px;
use view::prelude::*;

const SURFACE_INTERACTIVE: &str = "[data-channel-textarea], button, a, input, textarea, select, [role=\"button\"]";

/// `filled`: the topic to show, and how often one was given; the next one takes the place of what is there.
#[component]
pub fn ChannelOverviewTopicEditor(channel: Rc<Channel>, form: FormHandle<FormInputs>, filled: (Str, u32)) -> Node {
    let (initial, hydration) = filled;
    let label_id = use_id();
    let error_id = use_id();
    let editable_id = use_id();
    let wrapper = use_ref(|| None::<HtmlElement>);
    let editable = use_ref(|| None::<HtmlElement>);
    let field = use_ref(|| None::<RichTextFieldHandle>);
    let is_picking = use_state(|| false);
    let topic = use_state(with!((initial) move || initial));
    let hydrated = use_ref(with!((initial) move || initial));
    use_layout_effect(hydration, with!((initial) move || {
        hydrated.set(initial.clone());
        topic.set(initial);
        let found = wrapper.get().and_then(|wrapper| wrapper.query_selector("[data-channel-textarea]").ok().flatten());
        editable.set(found.map(|element| element.unchecked_into()));
    }));
    let now = topic.get();
    use_effect(now.clone(), with!((now, initial) move || {
        let is_changed = now != hydrated.get();
        set_meaningful_form_value(form, field!(topic), now.as_str().to_owned(), initial.as_str().to_owned(), is_changed);
    }));
    let focus = move || {
        if let Some(field) = field.get() {
            field.focus.run();
        }
    };
    let picker = Callback::new(move |PopoutRender { on_close, .. }: PopoutRender| {
        let close = on_close.clone();
        let on_select = Callback::new(move |(emoji, shift): (Rc<FlatEmoji>, bool)| {
            let is_taken = field.get().is_some_and(|field| field.insert_emoji.call(emoji));
            if is_taken && !shift {
                close.run();
            }
            is_taken
        });
        EMOJI_PICKER.call(EmojiPick { on_select, on_close, channel: None, as_reaction: false })
    });
    let error = form.error("topic").filter(|error| !error.is_empty());
    let input = RICH_TEXT_FIELD.call(RichTextField {
        channel: Some(channel),
        markdown_flags: flags_for(MarkdownContext::StandardWithoutJumbo),
        disabled: false,
        anchor: None,
        value: initial,
        placeholder: tr!("Add a topic to this channel"),
        max_length: MAX_TOPIC_LENGTH,
        class_name: styles::topicInput.into(),
        id: editable_id.clone(),
        labelled_by: label_id.clone(),
        described_by: error.as_ref().map(|_| error_id.clone()),
        error_id: error.as_ref().map(|_| error_id.clone()),
        field,
        on_change: Callback::new(move |now: Str| topic.set(now)),
        on_hydrated: Callback::new(move |now: Str| {
            hydrated.set(now.clone());
            topic.set(now);
        }),
        on_exceed_max_length: Callback::new(|()| {
            show_generic_error_modal(Some(tr!("Channel topic is too long.")), tr!("Shorten the topic and try again."));
        }),
    });
    let surface = if error.is_some() { form_styles::error } else { form_styles::focusable };
    let picking = if is_picking.get() { styles::emojiButtonActive } else { styles::emojiButtonInactive };
    jsx! {
        <fieldset className={form_styles::fieldset} data-flx="channel.channel-tabs.channel-overview-tab.channel-overview-topic-editor.fieldset">
            <div className={form_styles::labelContainer} data-flx="channel.channel-tabs.channel-overview-tab.channel-overview-topic-editor.div">
                <label id={label_id} className={form_styles::label} htmlFor={editable_id}
                    onPointerDown={move |e: PointerEvent| { e.prevent_default(); focus(); }}
                    data-flx="channel.channel-tabs.channel-overview-tab.channel-overview-topic-editor.label.prevent-default">
                    {tr!("Topic")}
                </label>
            </div>
            <div className={form_styles::inputGroup} data-flx="channel.channel-tabs.channel-overview-tab.channel-overview-topic-editor.div--2">
                <FocusRing within ringTarget={wrapper} focusTarget={wrapper} offset={-2.0}
                    data-flx="channel.channel-tabs.channel-overview-tab.channel-overview-topic-editor.focus-ring--3">
                    <div ref={wrapper} className={cx![form_styles::textareaWrapper, surface_styles::surface, surface]}
                        onPointerDown={move |e: PointerEvent| {
                            let on = e.target().and_then(|on| on.dyn_into::<web::Element>().ok());
                            if !on.is_some_and(|on| matches!(on.closest(SURFACE_INTERACTIVE), Ok(Some(_)))) {
                                e.prevent_default();
                                focus();
                            }
                        }}
                        data-flx="channel.channel-tabs.channel-overview-tab.channel-overview-topic-editor.div.prevent-default">
                        {Node::keyed_fragment(Some(hydration.to_string().into()), vec![input])}
                        <div className={form_styles::textareaActions} data-flx="channel.channel-tabs.channel-overview-tab.channel-overview-topic-editor.div--3">
                            <Popout position={Placement::BOTTOM_END} animationType={PopoutAnimation::None} offsetMainAxis={8.0}
                                offsetCrossAxis={-32.0} onOpen={move || is_picking.set(true)} onClose={move || is_picking.set(false)}
                                returnFocusRef={ElementRef::from(editable)} render={picker}
                                data-flx="channel.channel-tabs.channel-overview-tab.channel-overview-topic-editor.popout">
                                <FocusRing offset={-2.0} data-flx="channel.channel-tabs.channel-overview-tab.channel-overview-topic-editor.focus-ring--2">
                                    <button type="button" className={cx![styles::emojiButton, picking]} aria-label={tr!("Insert emoji")}
                                        aria-haspopup="dialog" aria-expanded={is_picking.get()}
                                        data-flx="channel.channel-tabs.channel-overview-tab.channel-overview-topic-editor.emoji-button">
                                        <SmileyIcon size={rem_from_px(20.0)} weight={Weight::Fill}
                                            data-flx="channel.channel-tabs.channel-overview-tab.channel-overview-topic-editor.smiley-icon--2" />
                                    </button>
                                </FocusRing>
                            </Popout>
                            <div className={form_styles::characterCountContainer}
                                data-flx="channel.channel-tabs.channel-overview-tab.channel-overview-topic-editor.div--4">
                                <CharacterCounter currentLength={utf16_len(&now) as i64} maxLength={i64::from(MAX_TOPIC_LENGTH)} />
                            </div>
                        </div>
                    </div>
                </FocusRing>
                {error.map(|error| jsx! {
                    <span id={error_id} className={form_styles::errorText}
                        data-flx="channel.channel-tabs.channel-overview-tab.channel-overview-topic-editor.span">
                        {error}
                    </span>
                })}
            </div>
        </fieldset>
    }
}
