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

mod element;
mod presence;
mod target;
mod transition;
mod value;

pub use element::*;
pub use presence::{use_is_present, AnimatePresence, PresenceMode};
pub use target::{Animate, Initial, MotionStyle, Target, Val, Variants};
pub use transition::{Ease, Repeat, Transition};
pub use value::{use_motion_value, use_transform, MotionValue};
