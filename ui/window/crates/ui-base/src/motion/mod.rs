// SPDX-License-Identifier: AGPL-3.0-or-later

//! Movement: what framer-motion and animejs do in the source.
//!
//! ```ignore
//! <AnimatePresence mode={PresenceMode::Wait} initial={false}>
//!     {open.then(|| jsx! {
//!         <motion::Div key="panel" className={styles::panel}
//!             initial={target! { "height" => 0, "opacity" => 0 }}
//!             animate={target! { "height" => "auto", "opacity" => 1 }}
//!             exit={target! { "height" => 0, "opacity" => 0 }}
//!             transition={Transition::tween(0.2).ease(Ease::EaseOut)}>
//!             {children}
//!         </motion::Div>
//!     })}
//! </AnimatePresence>
//! ```
//! Components follow in `element`; `x`, `y`, `scale`, `rotate` are parts of the
//! transform, as in framer-motion; the rest are CSS properties.

mod anime;
mod anime_element;
mod anime_presence;
mod css;
mod element;
mod frame;
mod gestures;
mod group;
mod mix;
mod native;
mod presence;
mod projection;
mod solve;
mod state;
mod target;
mod track;
mod transition;
mod value;
mod visual;

pub use anime::{anime, Anime};
pub use anime_element::{AnimeButton, AnimeSpan};
#[doc(hidden)]
pub use anime_element::{render as render_anime, same as same_anime, AnimeBuilder, AnimeTag};
pub use anime_presence::AnimePresence;
pub use element::*;
pub use presence::{use_is_present, use_presence, AnimatePresence, PresenceMode};
pub use target::{Animate, Initial, MotionStyle, Target, Val, Variants};
pub use transition::{Ease, Repeat, Transition};
pub use value::{
    animate, use_motion_value, use_motion_value_event, use_reduced_motion, use_transform, Following, MotionValue, Playing,
};

/// Where a movement stands after each of `times` (ms); for tests.
#[doc(hidden)]
pub fn sample(from: Val, to: Val, transition: &Transition, times: &[f64]) -> Vec<Val> {
    let options = &transition.0;
    let way = if options.kind == Some(transition::Kind::Spring) {
        solve::Way::spring(&from, &to, options.velocity.unwrap_or(0.0), None, options)
    } else {
        let duration = options.duration.map_or(300.0, |seconds| seconds * 1000.0);
        solve::Way::frames(&[from, to], options.times.as_deref(), &solve::eases_of(options), duration, options)
    };
    times.iter().map(|time| way.at(*time)).chain([Val::Num(way.total)]).collect()
}
