// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/emoji_picker/SkinToneSelector.tsx

use super::emoji_picker_constants::EMOJI_CLAP;
use base::tr;
use base::unicode_emojis::SKIN_TONE_SURROGATES;
use css::EmojiPicker as styles;
use state::component_bus::EMOJI_PICKER_RERENDER;
use state::emoji;
use state::expressions::emoji_utils::get_emoji_url;
use ui_base::accessibility::accessibility;
use ui_base::motion::{self, AnimatePresence, Transition};
use ui_base::target;
use view::prelude::*;

fn label_of(surrogate: &str) -> Str {
    match surrogate {
        "" => tr!("Default skin tone"),
        "🏻" => tr!("Light skin tone"),
        "🏼" => tr!("Medium-light skin tone"),
        "🏽" => tr!("Medium skin tone"),
        "🏾" => tr!("Medium-dark skin tone"),
        "🏿" => tr!("Dark skin tone"),
        _ => tr!("Skin tone"),
    }
}

fn clap_image(skin_tone: &str) -> Option<String> {
    get_emoji_url(&format!("{EMOJI_CLAP}{skin_tone}")).map(|url| format!("url({url})"))
}

#[component]
fn SkinTonePicker(is_open: bool, on_close: Callback, skin_tone: Str) -> Node {
    let reduced = accessibility().use_reduced_motion();
    let hidden = if reduced {
        target! { "opacity" => 1, "height" => "auto" }
    } else {
        target! { "opacity" => 0, "height" => 0 }
    };
    let at_once = reduced.then(|| Transition::tween(0.0));
    let others = std::iter::once("").chain(SKIN_TONE_SURROGATES).filter(|tone| *tone != &*skin_tone).map(Str::from);
    let tones = std::iter::once(skin_tone.clone()).chain(others).enumerate();
    let options = tones.map(|(index, tone)| {
        let away = |scale: i32| if reduced { target! { "opacity" => 1, "scale" => 1 } } else { target! { "opacity" => 0, "scale" => scale } };
        let select = with!((tone, on_close) move || {
            emoji().set_skin_tone(&tone);
            EMOJI_PICKER_RERENDER.dispatch(());
            on_close.run();
        });
        jsx! {
            <motion::Button key={if tone.is_empty() { Str::from("default") } else { tone.clone() }} type="button"
                initial={away((index == 0) as i32)} animate={target! { "opacity" => 1, "scale" => 1 }} exit={away(0)}
                transition={at_once.clone()} className={styles::skinTonePickerItem} aria-label={label_of(&tone)}
                aria-pressed={tone == skin_tone} onClick={select}
                data-flx="channel.emoji-picker.skin-tone-selector.skin-tone-picker.skin-tone-picker-item.select.button">
                <div className={styles::skinTonePickerItemImage} style={style! { "background-image" => clap_image(&tone) }}
                    data-flx="channel.emoji-picker.skin-tone-selector.skin-tone-picker.skin-tone-picker-item-image" />
            </motion::Button>
        }
    });
    jsx! {
        <AnimatePresence>
            {is_open.then(|| jsx! {
                <motion::Div initial={hidden.clone()} animate={target! { "opacity" => 1, "height" => "auto" }} exit={hidden}
                    transition={at_once.clone()} className={styles::skinTonePickerOptions}
                    data-flx="channel.emoji-picker.skin-tone-selector.skin-tone-picker.skin-tone-picker-options">
                    {options.collect::<Vec<_>>()}
                </motion::Div>
            })}
        </AnimatePresence>
    }
}

#[component]
pub fn SkinToneSelector() -> Node {
    let is_open = use_state(|| false);
    let skin_tone = emoji().skin_tone();
    let selector = use_ref(|| None::<HtmlElement>);
    let expanded = is_open.get();
    use_effect(expanded, move || {
        expanded.then(|| {
            Listener::new(&dom::document(), "mousedown", move |event: web::MouseEvent| {
                let target = event.target().and_then(|target| target.dyn_into::<web::Node>().ok());
                if selector.get().is_some_and(|selector| !selector.contains(target.as_ref())) {
                    is_open.set(false);
                }
            })
        })
    });
    jsx! {
        <div ref={selector} className={styles::skinToneSelectorContainer}
            data-flx="channel.emoji-picker.skin-tone-selector.skin-tone-selector-container">
            <SkinTonePicker isOpen={expanded} onClose={move || is_open.set(false)} skinTone={skin_tone.clone()} />
            <motion::Button type="button" className={styles::skinTonePickerButton} aria-label={tr!("Skin tone")}
                aria-expanded={expanded} onClick={move || is_open.set(true)}
                style={style! { "background-image" => clap_image(&skin_tone) }}
                initial={target! { "opacity" => 1, "scale" => 1 }} animate={target! { "opacity" => 1, "scale" => 1 }}
                exit={target! { "opacity" => 0, "scale" => 0 }}
                data-flx="channel.emoji-picker.skin-tone-selector.skin-tone-picker-button.skin-tone-picker-button.click" />
        </div>
    }
}
