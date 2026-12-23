// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/hooks/useTextareaDraftAndTyping.ts

use crate::typing::rolling_typing_sender;
use base::Id;
use editor::composer::textarea_segment_manager::{MentionSegment, TextareaSegmentManager};
use editor::core::wide::Wide;
use state::messaging::composer_key::ComposerKey;
use state::messaging::draft_commands::{create_draft, delete_draft, owns_active_drafts};
use state::messaging::messaging_drafts::segments_equal;
use std::rc::Rc;
use view::prelude::*;

const DRAFT_SAVE_DELAY_MS: i32 = 400;

#[derive(Clone)]
pub struct TextareaDraftAndTyping {
    pub draft_owner: Option<Str>,
    /// Where the draft is kept.
    pub draft_key: ComposerKey,
    /// Who hears that one is typing; `None`: nobody.
    pub typing_channel_id: Option<Id>,
    pub value: State<Wide>,
    pub draft: Option<Str>,
    pub draft_segments: Rc<[MentionSegment]>,
    pub previous_value: Ref<Wide>,
    pub segment_manager: Ref<TextareaSegmentManager>,
    pub enabled: bool,
    pub typing_enabled: bool,
}

#[derive(Clone, PartialEq)]
struct PendingDraft {
    key: ComposerKey,
    value: Str,
    segments: Vec<MentionSegment>,
}

pub fn use_textarea_draft_and_typing(options: TextareaDraftAndTyping) {
    let TextareaDraftAndTyping {
        draft_owner: owner,
        draft_key: key,
        typing_channel_id,
        value,
        draft,
        draft_segments,
        previous_value,
        segment_manager,
        enabled,
        typing_enabled,
    } = options;
    let is_restoring = use_ref(|| false);
    let pending = use_ref(|| None::<PendingDraft>);
    let typing_previous = use_ref(|| None::<(Option<Id>, Str)>);
    let current_draft = use_ref(|| (None::<Str>, Rc::<[MentionSegment]>::from([])));
    use_effect(
        (draft.clone(), draft_segments.clone()),
        with!((draft, draft_segments) move || current_draft.set((draft, draft_segments))),
    );
    // The field is not hydrated by what is being put back from the draft itself.
    let restoring = move || {
        is_restoring.set(true);
        let done = Timer::after(0, move || is_restoring.set(false));
        move || {
            drop(done);
            is_restoring.set(false);
        }
    };
    use_effect(
        (owner.clone(), key.clone(), enabled),
        with!((owner, key) move || {
            (!enabled).then(|| {
                if let Some(channel) = typing_channel_id {
                    rolling_typing_sender::stop_typing(channel);
                }
                pending.set(None);
                if current_draft.get().0.is_some_and(|draft| !draft.is_empty()) {
                    delete_draft(owner.as_deref(), &key);
                }
                segment_manager.update(TextareaSegmentManager::clear);
                let guard = restoring();
                value.set(Wide::default());
                previous_value.set(Wide::default());
                guard
            })
        }),
    );
    use_effect(
        (owner.clone(), draft.clone(), draft_segments.clone()),
        with!((owner) move || {
            let draft = draft.filter(|draft| !draft.is_empty() && owns_active_drafts(owner.as_deref()))?;
            let draft = Wide::from(&*draft);
            let guard = restoring();
            segment_manager.update(|manager| manager.set_segments(draft_segments.to_vec()));
            if rx::untracked(|| value.get()) != draft {
                value.set(draft.clone());
            }
            previous_value.set(draft);
            Some(guard)
        }),
    );
    let flush = use_latest(with!((owner) move |(): ()| {
        let Some(waiting) = pending.take() else { return };
        let (draft, segments) = current_draft.get();
        if *waiting.value == *draft.unwrap_or_default() && segments_equal(&waiting.segments, &segments) {
            return;
        }
        if waiting.value.is_empty() {
            delete_draft(owner.as_deref(), waiting.key);
        } else {
            create_draft(owner.as_deref(), waiting.key, &waiting.value, Some(&waiting.segments));
        }
    }));
    use_effect(
        (owner.clone(), key.clone(), value.get()),
        with!((owner, key, flush) move || {
            if is_restoring.get() || !owns_active_drafts(owner.as_deref()) {
                return None;
            }
            let text = rx::untracked(|| value.get()).text().into();
            let segments = segment_manager.with(TextareaSegmentManager::segments_copy);
            pending.set(Some(PendingDraft { key, value: text, segments }));
            Some(Timer::after(DRAFT_SAVE_DELAY_MS, move || flush.call(())))
        }),
    );
    use_effect(key, with!((flush) move || move || flush.call(())));
    use_effect((), move || {
        let flush = Callback::new(move |(): ()| {
            flush.call(());
            host::storage::flush_pending();
        });
        let scope = host::storage::app().before_scope_change(with!((flush) move |_| flush.call(())));
        let on = |kind| Listener::new(&dom::window(), kind, with!((flush) move |_: web_sys::Event| flush.call(())));
        let leaving = [on("pagehide"), on("beforeunload")];
        move || drop((scope, leaving))
    });
    use_effect((typing_channel_id, value.get(), enabled, typing_enabled), move || {
        let text: Str = rx::untracked(|| value.get()).text().into();
        let previous = typing_previous.get();
        typing_previous.set(Some((typing_channel_id, text.clone())));
        let Some(channel) = typing_channel_id.filter(|_| !is_restoring.get()) else { return };
        let previous = previous.filter(|(known, _)| *known == typing_channel_id).map(|(_, text)| text);
        rolling_typing_sender::handle_composer_change(channel, &text, previous.as_deref(), enabled && typing_enabled);
    });
}
