// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/{IncomingCallManager.tsx,IncomingCallManagerStateMachine.ts,IncomingCallPortal.ts}

// Without the pretended call of the developer menu.

mod card;
mod drag;
mod placement;

use crate::commands::call_commands::{join_call, reject_call};
use crate::engine::connection::connection;
use crate::state::presented_incoming_call::presented_incoming_call;
use base::Id;
use card::IncomingCallCard;
use css::IncomingCallManager as styles;
use placement::resolve_incoming_call_mode;
use std::cell::RefCell;
use std::rc::Rc;
use ::state::notification::sound::sound;
use ::state::notification::sound_utils::SoundType;
use ::state::voice::call_initiator::call_initiator;
use ::state::{call_state, channels, users, voice_states, Channel};
use ui_base::motion::AnimatePresence;
use ui_base::utils::app_zoom::app_zoom_viewport_size;
use view::dom;
use view::prelude::*;

/// Those that rang first stay first.
fn resolve_incoming_call_queue(previous: &[Id], incoming: &[Id]) -> Vec<Id> {
    let mut queue: Vec<Id> = previous.iter().copied().filter(|id| incoming.contains(id)).collect();
    for id in incoming {
        if !queue.contains(id) {
            queue.push(*id);
        }
    }
    queue
}

fn incoming_calls() -> Vec<Id> {
    let me = users().current_user_id();
    let own = connection().state();
    call_state()
        .get_active_calls()
        .iter()
        .map(|call| call.channel_id)
        .filter(|id| {
            call_state().is_user_pending_ringing(*id, me)
                && !(own.connected && own.channel == Some(*id))
                && !call_initiator().has_initiated(*id)
        })
        .collect()
}

fn resolve_initiator_user_id(channel: &Channel) -> Option<Id> {
    let me = users().current_user_id();
    let ringing = call_state().get_call(channel.id).map(|call| call.ringing.clone()).unwrap_or_default();
    let other = |ids: &[Id]| ids.iter().copied().find(|id| Some(*id) != me);
    let by_channel = if channel.is_dm() { other(&channel.recipient_ids) } else { other(&ringing) };
    by_channel.or(ringing.first().copied())
}

fn is_video_call(channel: Id) -> bool {
    let me = users().current_user_id();
    voice_states().get_all_voice_states_in_channel(None, channel).iter().any(|state| Some(state.user_id) != me && state.self_video.or(false))
}

thread_local! { static PORTAL_ROOT: RefCell<Option<HtmlElement>> = const { RefCell::new(None) }; }

/// Made when it is not on the page.
fn create_portal_root() -> Option<HtmlElement> {
    let document = dom::document();
    let known = PORTAL_ROOT.with_borrow(Clone::clone).filter(|root| document.body().is_some_and(|body| body.contains(Some(root))));
    if known.is_some() {
        return known;
    }
    let root = document.create_element("div").ok()?;
    root.set_class_name(styles::portalRoot);
    let _ = root.set_attribute("data-incoming-call-portal", "true");
    let _ = root.set_attribute("data-floating-ui-portal", "true");
    document.body()?.append_child(&root).ok()?;
    let root: HtmlElement = root.dyn_into().ok()?;
    PORTAL_ROOT.set(Some(root.clone()));
    Some(root)
}

#[component]
pub fn IncomingCallManager() -> Node {
    let viewport = use_state(|| app_zoom_viewport_size(&dom::document()));
    use_effect((), move || {
        Listener::new(&dom::window(), "resize", move |_: web::Event| viewport.set(app_zoom_viewport_size(&dom::document())))
    });
    let queue = use_state(Vec::<Id>::new);
    let incoming = incoming_calls();
    let own = connection().state();
    let should_ring = !incoming.is_empty() && !own.connected && !own.connecting;
    use_effect(incoming.clone(), with!((incoming) move || {
        let next = resolve_incoming_call_queue(&rx::untracked(|| queue.get()), &incoming);
        queue.set(next);
    }));

    let is_ringing = sound().is_incoming_call_active();
    let ring_enabled = sound().is_sound_type_enabled(SoundType::IncomingRing);
    use_effect((should_ring, ring_enabled, is_ringing), move || {
        if should_ring && ring_enabled && !is_ringing {
            sound().start_incoming_ring();
        } else if !should_ring && is_ringing {
            sound().stop_incoming_ring();
        }
    });
    use_effect((), || || sound().stop_incoming_ring());

    let active = queue.get().into_iter().find(|id| incoming.contains(id)).and_then(|id| channels().get_channel(id));
    let presented = active.as_ref().map(|channel| channel.id);
    use_effect(presented, move || {
        presented.map(|channel| {
            presented_incoming_call().present(channel);
            move || presented_incoming_call().withdraw(channel)
        })
    });
    // Looked up each time: clearing up after popouts (`schedule_floating_portal_sweep`) takes it away while it is empty.
    let Some(root) = create_portal_root() else { return Node::Empty };
    let card = active.map(|channel| {
        let id = channel.id;
        jsx! {
            <IncomingCallCard key={id} initiator={resolve_initiator_user_id(&channel).and_then(|user| users().get_user(user))}
                channel={channel} video={is_video_call(id)} mode={resolve_incoming_call_mode(viewport.get())}
                onAccept={Callback::new(move |()| join_call(id))} onDecline={Callback::new(move |()| reject_call(id))} />
        }
    });
    portal(jsx! { <AnimatePresence>{card}</AnimatePresence> }, &root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_to_ring_stays_first() {
        let [a, b, c] = [Id(1), Id(2), Id(3)];
        assert_eq!(resolve_incoming_call_queue(&[b, a], &[a, b, c]), [b, a, c]);
        assert_eq!(resolve_incoming_call_queue(&[b, a], &[a]), [a]);
    }
}
