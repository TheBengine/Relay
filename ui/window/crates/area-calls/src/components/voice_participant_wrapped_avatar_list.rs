// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/VoiceParticipantAvatarList.tsx (VoiceParticipantWrappedAvatarList)

use super::voice_participant_avatar_entries::{open_entry_menu, VoiceParticipantAvatarEntry};
use base::Id;
use css::VoiceParticipantAvatarList as styles;
use shared::avatar_stack::rem_from_px;
use shared::avatar_with_presence::AvatarWithPresence;
use std::rc::Rc;
use ui_base::accessibility::accessibility;
use ui_base::motion::{self, Ease, Transition};
use ui_base::target;
use ui_base::utils::app_zoom::app_rem_scale;
use view::prelude::*;

const DEFAULT_WRAPPED_AVATAR_GAP_PX: f64 = 12.0;
const WRAPPED_AVATAR_GAP_EPSILON: f64 = 0.25;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    Entering,
    Present,
    Exiting,
}
#[derive(Clone, PartialEq, Debug)]
struct Slot {
    key: Str,
    entry: VoiceParticipantAvatarEntry,
    phase: Phase,
}

fn present(entries: &[VoiceParticipantAvatarEntry]) -> Vec<Slot> {
    entries.iter().map(|entry| Slot { key: entry.key(), entry: entry.clone(), phase: Phase::Present }).collect()
}

/// Those who came slide in; those who left stay where they were until they have slid out.
fn reconcile(before: &[Slot], entries: &[VoiceParticipantAvatarEntry]) -> Vec<Slot> {
    let mut slots = present(entries);
    for slot in &mut slots {
        let was_here = before.iter().any(|old| old.key == slot.key && old.phase != Phase::Exiting);
        if !was_here {
            slot.phase = Phase::Entering;
        }
    }
    for (at, old) in before.iter().enumerate() {
        if !entries.iter().any(|entry| entry.key() == old.key) {
            slots.insert(at.min(slots.len()), Slot { phase: Phase::Exiting, ..old.clone() });
        }
    }
    slots
}

fn finished(slots: &mut Vec<Slot>, key: &Str, phase: Phase) {
    match phase {
        Phase::Present => {}
        Phase::Exiting => slots.retain(|slot| slot.key != *key || slot.phase != phase),
        Phase::Entering => slots.iter_mut().filter(|slot| slot.key == *key && slot.phase == phase).for_each(|slot| slot.phase = Phase::Present),
    }
}

fn use_row_gap(container: Ref<Option<web::Element>>) -> f64 {
    let gap = use_state(|| DEFAULT_WRAPPED_AVATAR_GAP_PX);
    use_layout_effect((), move || {
        let measure = move || {
            let Some(element) = container.get() else { return };
            let style = view::dom::window().get_computed_style(&element).ok().flatten();
            let measured = style.and_then(|style| style.get_property_value("row-gap").ok());
            let measured = measured.and_then(|gap| gap.trim_end_matches("px").parse::<f64>().ok());
            if let Some(measured) = measured.filter(|measured| (gap.get() - measured).abs() >= WRAPPED_AVATAR_GAP_EPSILON) {
                gap.set(measured);
            }
        };
        measure();
        let watch = container.get().map(|element| ResizeWatch::new(&[&element], move |_| measure()));
        let listener = Listener::new(&view::dom::window(), "resize", move |_: web::Event| measure());
        move || drop((watch, listener))
    });
    gap.get()
}

/// The people of a call as big avatars, as many rows as it takes. `entries` come sorted.
#[component]
pub fn VoiceParticipantWrappedAvatarList(
    entries: Vec<VoiceParticipantAvatarEntry>,
    guild: Option<Id>,
    channel: Option<Id>,
    class_name: Option<Str>,
) -> Node {
    let container = use_ref(|| None::<web::Element>);
    let avatar_size: u32 = match entries.len() {
        12.. => 50,
        8.. => 56,
        5.. => 64,
        _ => 72,
    };
    let animates = !accessibility().use_reduced_motion();
    let animated = use_state(|| present(&entries));
    let entries = Rc::new(entries);
    use_layout_effect((entries.clone(), animates), with!((entries) move || {
        let next = if animates { reconcile(&animated.get(), &entries) } else { present(&entries) };
        animated.set(next);
    }));
    let slots = if animates { animated.get() } else { present(&entries) };
    let slot_size = f64::from(avatar_size) * app_rem_scale() + use_row_gap(container);
    let slide = Transition::tween(0.22).ease(Ease::Bezier(0.22, 1.0, 0.36, 1.0));
    let pop = Transition::spring(520.0, 34.0).mass(0.6).of("opacity", Transition::tween(0.12).ease(Ease::EaseOut));
    let nodes = slots.into_iter().map(|slot| {
        let Slot { key, entry, phase } = slot;
        let (is_leaving, is_entering) = (phase == Phase::Exiting, animates && phase == Phase::Entering);
        let width = if is_leaving { 0.0 } else { slot_size };
        let done = with!((key) move || animated.update(|slots| finished(slots, &key, phase)));
        jsx! {
            <motion::Div
                key={format!("{key}:{}", if animates { "motion" } else { "static" })}
                className={styles::wrapAvatarSlot}
                onContextMenu={with!((entry) move |e: MouseEvent| open_entry_menu(&e, &entry, guild, channel))}
                initial={if is_entering { motion::Initial::from(target! { "width" => 0, "flex-basis" => 0 }) } else { motion::Initial::AtRest }}
                animate={animates.then(|| target! { "width" => width, "flex-basis" => width })}
                transition={slide.clone()}
                onAnimationComplete={done}
                data-flx="voice.voice-participant-avatar-list.voice-participant-wrapped-avatar-list.wrap-avatar-slot">
                <motion::Div
                    className={styles::wrapAvatar}
                    initial={if is_entering { motion::Initial::from(target! { "opacity" => 0, "scale" => 0.92 }) } else { motion::Initial::AtRest }}
                    animate={animates.then(|| target! {
                        "opacity" => if is_leaving { 0.0 } else { 1.0 },
                        "scale" => if is_leaving { 0.9 } else { 1.0 },
                    })}
                    transition={pop.clone()}
                    data-flx="voice.voice-participant-avatar-list.voice-participant-wrapped-avatar-list.wrap-avatar">
                    <AvatarWithPresence user={entry.user} size={avatar_size} speaking={entry.speaking} muted={entry.self_mute}
                        deafened={entry.self_deaf} guildId={guild} />
                </motion::Div>
            </motion::Div>
        }
    });
    jsx! {
        <div ref={container} className={cx![styles::wrapContainer, class_name]}
            style={style! { "--voice-participant-avatar-size" => rem_from_px(avatar_size.into()) }}
            data-flx="voice.voice-participant-avatar-list.voice-participant-wrapped-avatar-list.wrap-container">
            {nodes.collect::<Vec<_>>()}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ::state::User;

    fn entry(connection: &'static str) -> VoiceParticipantAvatarEntry {
        VoiceParticipantAvatarEntry {
            user: Rc::new(User::default()),
            connection: connection.into(),
            speaking: false,
            has_camera: false,
            has_screen_share: false,
            is_local: false,
            self_mute: false,
            self_deaf: false,
        }
    }

    #[test]
    fn coming_and_going() {
        let before = present(&[entry("a"), entry("b"), entry("c")]);
        let mut slots = reconcile(&before, &[entry("a"), entry("c"), entry("d")]);
        let phases = |slots: &[Slot]| slots.iter().map(|slot| (slot.entry.connection.to_string(), slot.phase)).collect::<Vec<_>>();
        let expected = [("a", Phase::Present), ("b", Phase::Exiting), ("c", Phase::Present), ("d", Phase::Entering)];
        assert_eq!(phases(&slots), expected.map(|(name, phase)| (name.to_string(), phase)));
        let (b, d) = (entry("b").key(), entry("d").key());
        finished(&mut slots, &b, Phase::Exiting);
        finished(&mut slots, &d, Phase::Entering);
        assert_eq!(slots, present(&[entry("a"), entry("c"), entry("d")]));
    }
}
