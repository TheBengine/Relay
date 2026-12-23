// SPDX-License-Identifier: AGPL-3.0-or-later

//! One step of several shown at a time; the next slides in and the height follows.

#[allow(clippy::module_inception)]
mod stepped_carousel;

pub use stepped_carousel::{SteppedCarousel, SteppedCarouselActions};
