// SPDX-License-Identifier: AGPL-3.0-or-later

use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Side {
    Top,
    Right,
    Bottom,
    Left,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Align {
    Start,
    End,
}

/// `"bottom-start"` is `Placement::BOTTOM_START`.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Placement {
    pub side: Side,
    pub align: Option<Align>,
}

macro_rules! names {
    ($($name:ident $text:literal $side:ident $align:expr;)*) => {
        impl Placement {
            $(pub const $name: Placement = Placement { side: Side::$side, align: $align };)*
            pub const ALL: &'static [Placement] = &[$(Self::$name),*];
            pub fn as_str(self) -> &'static str {
                $(if self == Self::$name { return $text; })*
                unreachable!()
            }
            pub fn parse(text: &str) -> Option<Self> {
                match text { $($text => Some(Self::$name),)* _ => None }
            }
        }
    };
}
names! {
    TOP "top" Top None;
    TOP_START "top-start" Top Some(Align::Start);
    TOP_END "top-end" Top Some(Align::End);
    RIGHT "right" Right None;
    RIGHT_START "right-start" Right Some(Align::Start);
    RIGHT_END "right-end" Right Some(Align::End);
    BOTTOM "bottom" Bottom None;
    BOTTOM_START "bottom-start" Bottom Some(Align::Start);
    BOTTOM_END "bottom-end" Bottom Some(Align::End);
    LEFT "left" Left None;
    LEFT_START "left-start" Left Some(Align::Start);
    LEFT_END "left-end" Left Some(Align::End);
}
impl fmt::Display for Placement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(self.as_str())
    }
}
impl fmt::Debug for Placement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}
