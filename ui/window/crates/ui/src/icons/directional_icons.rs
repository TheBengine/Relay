// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/icons/DirectionalIcons.tsx

//! Arrows with the class that turns them round where one reads from right to left.

use css::DirectionalIcons as styles;
use icons::{Icon, IconProps, IconRef};
use view::prelude::*;

fn mirrored(base: IconRef, props: IconProps, rest: Attrs) -> Node {
    let attrs = Attrs::new().set("data-flx", "ui.icons.directional-icons.mirrored-icon.mirrored").merge(rest);
    jsx! {
        <Icon icon={base} size={props.size} color={props.color} weight={props.weight} mirrored={props.mirrored} alt={props.alt}
            className={cx![styles::mirrored, props.class_name]} {..attrs}>{props.children}</Icon>
    }
}

macro_rules! directional {
    ($($name:ident)*) => {
        #[allow(non_snake_case)]
        mod draw {
            use super::*;
            $(pub fn $name(props: IconProps, rest: Attrs) -> Node {
                mirrored(icons::$name::ICON, props, rest)
            })*
        }
        icons::icons! { $($name = draw::$name)* }
    };
}
directional! { ArrowBendUpLeftIcon ArrowBendUpRightIcon ArrowLeftIcon ArrowRightIcon CaretLeftIcon CaretRightIcon }

/// How far the caret of something folded is turned.
pub fn get_collapsed_caret_angle() -> i32 {
    let root = dom::document().document_element().and_then(|root| root.get_attribute("dir"));
    if root.is_some_and(|dir| dir.eq_ignore_ascii_case("rtl")) { 90 } else { -90 }
}
