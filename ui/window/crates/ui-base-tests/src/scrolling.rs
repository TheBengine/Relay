// SPDX-License-Identifier: AGPL-3.0-or-later

mod hooks_page;
mod messages_page;
mod scroller_page;
mod virtual_page;

use view::prelude::*;

pub fn page(name: &str) -> Option<Node> {
    Some(match name {
        "scroller" => jsx! { <scroller_page::ScrollerPage /> },
        "scroller-horizontal" => jsx! { <scroller_page::ScrollerPage horizontal={true} /> },
        "hooks" => jsx! { <hooks_page::HooksPage /> },
        "messages" => jsx! { <messages_page::MessagesPage /> },
        "virtual list" => jsx! { <virtual_page::VirtualPage /> },
        _ => return None,
    })
}

/// What a script asks of the page: `dispatchEvent(new CustomEvent('cmd', {detail: 'to 100'}))`.
fn use_commands(run: impl Fn(&str, f64) + 'static) {
    let run = use_latest(move |(name, argument): (String, f64)| run(&name, argument));
    use_effect((), move || {
        Listener::new(&dom::window(), "cmd", move |e: web::CustomEvent| {
            let text = e.detail().as_string().unwrap_or_default();
            let (name, argument) = text.split_once(' ').unwrap_or((&text, "0"));
            run.call((name.to_owned(), argument.parse().unwrap_or(0.0)));
        })
    });
}
