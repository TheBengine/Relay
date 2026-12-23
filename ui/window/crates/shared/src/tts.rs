// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/utils/{TtsSpeechUtils.ts,VoiceTtsUtils.tsx}

//! Reads text aloud with a voice of this computer, never with one that sends the text to a service.
//! Left out: the source's own voice for Linux without one.

use rx::Obs;
use state::user_settings;
use std::cell::{Cell, RefCell};
use ui_base::accessibility::accessibility;
use view::prelude::*;
use wasm_bindgen::prelude::*;
use web::{SpeechSynthesis, SpeechSynthesisErrorCode, SpeechSynthesisErrorEvent, SpeechSynthesisUtterance, SpeechSynthesisVoice};

const CHUNK_LENGTH: usize = 180;
const KEEP_ALIVE_MS: i32 = 10_000;
const LOW_QUALITY_VOICES: [&str; 20] = [
    "albert", "bad news", "bahh", "bells", "boing", "bubbles", "cellos", "deranged", "fred", "good news", "grandma", "grandpa",
    "hysterical", "junior", "organ", "princess", "ralph", "trinoids", "whisper", "zarvox",
];

type Handler = Closure<dyn FnMut(SpeechSynthesisErrorEvent)>;
thread_local! {
    static SESSION: Cell<u32> = const { Cell::new(0) };
    /// What is being said now, kept so that the browser does not forget it before it ends.
    static CURRENT: RefCell<Option<(SpeechSynthesisUtterance, [Handler; 2])>> = const { RefCell::new(None) };
    static KEEP_ALIVE: RefCell<Option<Timer>> = const { RefCell::new(None) };
    static SPEAKING: &'static Obs<bool> = Box::leak(Box::new(Obs::new(false)));
}

fn synthesis() -> Option<SpeechSynthesis> {
    let window = web::window()?;
    js_sys::Reflect::get(&window, &"speechSynthesis".into()).ok().filter(|it| it.is_object())?;
    window.speech_synthesis().ok()
}
fn local_voices() -> Vec<SpeechSynthesisVoice> {
    let Some(synthesis) = synthesis() else { return Vec::new() };
    synthesis.get_voices().iter().map(|voice| voice.unchecked_into::<SpeechSynthesisVoice>()).filter(|voice| voice.local_service()).collect()
}

/// `TtsUtils.isSupported`
pub fn is_supported() -> bool {
    synthesis().is_some()
}
/// `TtsUtils.hasVoices`, which does not ask for voices either.
pub fn has_voices() -> bool {
    is_supported()
}
/// Followed while drawing.
pub fn is_speaking() -> bool {
    SPEAKING.with(|speaking| speaking.get())
}

fn preferred_names(locale: &str) -> &'static [&'static str] {
    match locale {
        "en-GB" => &["google uk english female", "daniel", "serena", "kate"],
        "en-US" => &["google us english", "samantha", "alex", "ava", "allison", "susan"],
        _ if locale.split('-').next() == Some("en") => {
            &["google us english", "samantha", "alex", "ava", "allison", "susan", "google uk english female", "daniel"]
        }
        _ => &[],
    }
}

/// Which of the voices, given as name, address, language and whether it is the computer's own choice.
fn choose_voice(voices: &[(String, String, String, bool)], locale: &str) -> Option<usize> {
    let plain = |text: &str| {
        let mut depth = 0;
        let outside = |letter: &char| {
            depth += i32::from(*letter == '(');
            let is_outside = depth == 0;
            depth -= i32::from(*letter == ')' && depth > 0);
            is_outside
        };
        let kept: String = text.to_lowercase().chars().filter(outside).collect();
        kept.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let normal = |locale: &str| locale.replace('_', "-").to_lowercase();
    let pick = |fits: &dyn Fn(&str) -> bool, names: &[&str]| {
        let good: Vec<usize> = (0..voices.len())
            .filter(|index| {
                let (name, uri, lang, _) = &voices[*index];
                fits(&normal(lang)) && ![plain(name), plain(uri)].iter().any(|it| LOW_QUALITY_VOICES.contains(&it.as_str()))
            })
            .collect();
        let named = |wanted: &&str| {
            good.iter().find(|index| plain(&voices[**index].0).contains(*wanted) || plain(&voices[**index].1).contains(*wanted))
        };
        names.iter().find_map(named).or_else(|| good.iter().find(|index| voices[**index].3)).or(good.first()).copied()
    };
    let target = normal(locale);
    let language = target.split('-').next().unwrap_or_default().to_owned();
    pick(&|lang| lang == target || lang.starts_with(&format!("{target}-")), preferred_names(locale))
        .or_else(|| pick(&|lang| lang.split('-').next() == Some(&language), preferred_names(&language)))
        .or_else(|| pick(&|_| true, &[]))
}

/// The text in pieces, because browsers stop in the middle of a long one.
fn chunks(text: &str) -> Vec<String> {
    let mut rest: Vec<char> = text.split_whitespace().collect::<Vec<_>>().join(" ").chars().collect();
    let mut found = Vec::new();
    while rest.len() > CHUNK_LENGTH {
        let last = |ends: &dyn Fn(char) -> bool| {
            (1..=CHUNK_LENGTH).rev().find(|index| rest.get(*index) == Some(&' ') && ends(rest[index - 1])).filter(|at| *at > CHUNK_LENGTH / 2)
        };
        let boundary = last(&|letter| ".!?;:,".contains(letter)).or_else(|| last(&|_| true)).unwrap_or(CHUNK_LENGTH);
        let after = rest.split_off(boundary);
        found.push(rest.iter().collect::<String>().trim().to_owned());
        rest = after.into_iter().skip_while(|letter| *letter == ' ').collect();
    }
    found.push(rest.into_iter().collect());
    found.retain(|chunk: &String| !chunk.is_empty());
    found
}

/// `rate`: `None` for the speed in the settings. `on_end` hears whether it went well; not after [`stop`].
pub fn speak(text: &str, rate: Option<f64>, on_end: Callback<bool>) {
    stop();
    let voices = local_voices();
    let shown: Vec<_> = voices.iter().map(|voice| (voice.name(), voice.voice_uri(), voice.lang(), voice.default())).collect();
    let locale = rx::untracked(|| user_settings().locale());
    let Some(voice) = choose_voice(&shown, &locale).or((!voices.is_empty()).then_some(0)).map(|index| voices[index].clone()) else {
        return on_end.call(false);
    };
    let rate = rate.unwrap_or_else(|| rx::untracked(|| accessibility().tts_rate()));
    let session = SESSION.get();
    say_next(chunks(text).into(), voice, rate as f32, session, on_end);
}

fn say_next(mut rest: std::collections::VecDeque<String>, voice: SpeechSynthesisVoice, rate: f32, session: u32, on_end: Callback<bool>) {
    if session != SESSION.get() {
        return;
    }
    let (Some(synthesis), Some(chunk)) = (synthesis(), rest.pop_front()) else {
        SPEAKING.with(|speaking| speaking.set(false));
        return on_end.call(true);
    };
    let Ok(utterance) = SpeechSynthesisUtterance::new_with_text(&chunk) else { return on_end.call(false) };
    utterance.set_rate(rate);
    utterance.set_voice(Some(&voice));
    let ended = with!((on_end, voice) move |_: SpeechSynthesisErrorEvent| {
        // Not from inside its own handler, which the next piece replaces.
        let (rest, voice, on_end) = (rest.clone(), voice.clone(), on_end.clone());
        view::spawn(async move { say_next(rest, voice, rate, session, on_end) });
    });
    let failed = move |event: SpeechSynthesisErrorEvent| {
        let is_stopped = matches!(event.error(), SpeechSynthesisErrorCode::Canceled | SpeechSynthesisErrorCode::Interrupted);
        if session == SESSION.get() && !is_stopped {
            SPEAKING.with(|speaking| speaking.set(false));
            on_end.call(false);
        }
    };
    let handlers = [Closure::new(ended) as Handler, Closure::new(failed) as Handler];
    utterance.set_onend(Some(handlers[0].as_ref().unchecked_ref()));
    utterance.set_onerror(Some(handlers[1].as_ref().unchecked_ref()));
    synthesis.resume();
    synthesis.speak(&utterance);
    SPEAKING.with(|speaking| speaking.set(true));
    CURRENT.set(Some((utterance, handlers)));
    keep_alive();
}

/// Chromium falls silent after a quarter of a minute without this.
fn keep_alive() {
    let again = || {
        if let Some(synthesis) = synthesis().filter(|it| it.speaking()) {
            synthesis.pause();
            synthesis.resume();
            keep_alive();
        }
    };
    KEEP_ALIVE.set(Some(Timer::after(KEEP_ALIVE_MS, again)));
}

pub fn stop() {
    SESSION.set(SESSION.get() + 1);
    KEEP_ALIVE.set(None);
    if let Some(synthesis) = synthesis() {
        synthesis.cancel();
        synthesis.resume();
    }
    SPEAKING.with(|speaking| speaking.set(false));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_texts_are_cut_at_the_end_of_a_sentence_or_word() {
        assert_eq!(chunks("  Hello   there "), ["Hello there"]);
        assert!(chunks(" ").is_empty());
        let sentence = format!("{}. {}", "a".repeat(120), "b".repeat(100));
        assert_eq!(chunks(&sentence), [format!("{}.", "a".repeat(120)), "b".repeat(100)]);
        assert_eq!(chunks(&"x".repeat(200)).iter().map(String::len).collect::<Vec<_>>(), [180, 20]);
    }

    #[test]
    fn a_voice_of_the_own_language_is_chosen() {
        let voice = |name: &str, lang: &str, own: bool| (name.to_owned(), name.to_owned(), lang.to_owned(), own);
        let voices = [voice("Zarvox", "en-GB", true), voice("Anna", "de-DE", true), voice("Daniel (Enhanced)", "en_GB", false), voice("Kate", "en-GB", false)];
        assert_eq!(choose_voice(&voices, "en-GB"), Some(2));
        assert_eq!(choose_voice(&voices, "de"), Some(1));
        assert_eq!(choose_voice(&voices, "da"), Some(1));
        assert_eq!(choose_voice(&voices[..1], "en-GB"), None);
    }
}
