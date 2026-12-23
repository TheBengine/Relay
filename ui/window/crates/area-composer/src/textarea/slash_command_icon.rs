// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/icons/SlashCommandIcon.tsx

use icons::IconProps;
use view::prelude::*;

const PATH: &str = "M7 4h10a3 3 0 0 1 3 3v10a3 3 0 0 1-3 3H7a3 3 0 0 1-3-3V7a3 3 0 0 1 3-3ZM14.05 6.75h1.9L9.95 17.25h-1.9z";

fn draw(props: IconProps, rest: Attrs) -> Node {
    let size = props.size.unwrap_or("24".into());
    jsx! {
        <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width={size.clone()} height={size} className={props.class_name}
            aria-hidden="true" data-flx="ui.icons.slash-command-icon.svg" {..rest}>
            <path d={PATH} fill="currentColor" fill-rule="evenodd" data-flx="ui.icons.slash-command-icon.path" />
        </svg>
    }
}

icons::icons! {
    SlashCommandIcon = draw
}
