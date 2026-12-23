// SPDX-License-Identifier: AGPL-3.0-or-later
// From the part of LexicalChannelTextareaContent.tsx that asks before many people are told

use super::use_message_submission::OutgoingMessage;
use crate::components::channel_stickers_area::message_sticker;
use crate::components::mention_everyone_popout::MentionEveryonePopout;
use base::Id;
use editor::composer::composer_handle::ComposerHandle;
use state::channel::channel_sticker_commands::remove_pending_sticker;
use state::channel_sticker;
use state::messaging::mention_confirmation_state_machine::{
    transition_mention_confirmation_snapshot, MentionConfirmationEvent as Event, MentionConfirmationInfo, MentionConfirmationSnapshot,
};
use ui_base::floating::Placement;
use ui_base::popover::{PopoutDefinition, PopoutRender};
use ui_base::state::popouts;
use view::prelude::*;

/// `source_content`: what stands in the field now; the question goes when that changes.
pub fn use_mention_confirmation(
    channel_id: Id,
    container: Ref<Option<HtmlElement>>,
    editable: Ref<Option<HtmlElement>>,
    handle: Ref<Option<ComposerHandle>>,
    source_content: Str,
    send: Callback<OutgoingMessage, bool>,
) -> Callback<MentionConfirmationInfo> {
    let snapshot = use_state(MentionConfirmationSnapshot::default);
    let tell = move |event: Event| {
        let next = rx::untracked(|| transition_mention_confirmation_snapshot(&snapshot.get(), event));
        if rx::untracked(|| snapshot.get()) != next {
            snapshot.set(next);
        }
    };
    use_effect(source_content.clone(), with!((source_content) move || tell(Event::ComposerChanged { source_content })));
    let confirm = use_latest(move |(): ()| {
        let Some(pending) = rx::untracked(|| snapshot.get()).pending else { return };
        let sticker = rx::untracked(|| channel_sticker().get_pending_sticker(channel_id));
        let stickers = sticker.iter().map(|sticker| message_sticker(sticker)).collect();
        let outgoing = OutgoingMessage { content: pending.content.clone(), stickers, tts: pending.tts, ..Default::default() };
        if send.call(outgoing) {
            tell(Event::Confirmed);
            if sticker.is_some() {
                remove_pending_sticker(channel_id);
            }
        }
    });
    let cancel = use_latest(move |(): ()| {
        tell(Event::Dismissed);
        if let Some(handle) = handle.get() {
            handle.focus();
        }
    });
    use_effect(snapshot.get().pending, move || {
        let pending = rx::untracked(|| snapshot.get()).pending?;
        let container = container.get()?;
        let key = Str::from(format!("mention-everyone-{channel_id}"));
        let render = with!((confirm, cancel) move |PopoutRender { on_close, .. }: PopoutRender| {
            let then_close = |act: Callback<()>| with!((on_close) move || {
                act.call(());
                on_close.call(());
            });
            jsx! {
                <MentionEveryonePopout
                    mention_type={pending.mention_type}
                    member_count={pending.member_count}
                    role_name={pending.role_name.clone()}
                    on_confirm={then_close(confirm.clone())}
                    on_cancel={then_close(cancel.clone())}
                />
            }
        });
        let mut popout = PopoutDefinition::new(key.clone(), Placement::TOP_START, &container, render);
        popout.offset_main_axis = 8.0;
        popout.should_auto_update = true;
        popout.return_focus_ref = Some(editable.into());
        popout.on_close_request = Some(Callback::new(move |_| {
            cancel.call(());
            true
        }));
        popouts().open(popout);
        Some(move || popouts().request_close(&key))
    });
    use_latest(move |info: MentionConfirmationInfo| {
        tell(Event::Requested { info, current_source_content: source_content.clone() });
    })
}
