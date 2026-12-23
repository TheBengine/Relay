// SPDX-License-Identifier: AGPL-3.0-or-later

use super::use_commands;
use crate::log;
use ui_base::scroller::{use_scroller, Alignment, Glide, Resized, Reveal, ScrollAxis, Scrollbar, Scroller};
use view::prelude::*;

#[component]
pub fn ScrollerPage(horizontal: bool) -> Node {
    let scroller = use_scroller();
    let rows = use_state(|| 40);
    let content = use_state(|| None::<f64>);
    use_commands(move |command, n| {
        let done = Glide::JUMP.then(|| log("done"));
        let callback = done.callback.clone();
        let show = |how: Reveal| {
            if let Some(row) = dom::document().get_element_by_id(&format!("row-{n}")) {
                scroller.reveal_element(row.unchecked_ref(), Reveal { callback: callback.clone(), ..how });
            }
        };
        match command {
            "rows" => rows.set(n as usize),
            "estimate" => content.set(Some(n)),
            "to" => scroller.scroll_to(n, done),
            "glide" => scroller.scroll_to(n, Glide { animate: true, ..done }),
            "merge" => scroller.merge_to(n, callback),
            "stop" => scroller.cancel_scroll(),
            "forward" => scroller.page_forward(done),
            "back" => scroller.page_backward(done),
            "end" => scroller.jump_to_end_edge(done),
            "start" => scroller.jump_to_start_edge(done),
            "nearest" => show(Reveal { padding: 5.0, ..Reveal::default() }),
            "center" => show(Reveal { alignment: Some(Alignment::Center), ..Reveal::default() }),
            "top" => show(Reveal { prefer_start_edge: true, padding: 5.0, ..Reveal::default() }),
            "bottom" => show(Reveal { alignment: Some(Alignment::End), padding: 5.0, ..Reveal::default() }),
            _ => {}
        }
    });
    let row = if horizontal {
        style! { "width" => "50px", "height" => "40px", "flex-shrink" => "0" }
    } else {
        style! { "height" => "30px", "flex-shrink" => "0" }
    };
    jsx! {
        <div style={style! { "width" => "300px", "height" => if horizontal { "auto" } else { "200px" } }}>
            <Scroller
                handle={scroller}
                orientation={if horizontal { ScrollAxis::Horizontal } else { ScrollAxis::Vertical }}
                className="mine"
                contentClassName="inner"
                key="s"
                data-flx="page.scroller"
                style={style! { "color" => "red" }}
                estimatedContentSize={content.get()}
                scrollbar={if horizontal { Scrollbar::Regular } else { Scrollbar::Thin }}
                fade={!horizontal}
                onScrollIntent={|| log("intent")}
                onResize={|(entry, which): (web::ResizeObserverEntry, Resized)| {
                    let name = if which == Resized::Container { "container" } else { "content" };
                    log(format!("{name}:{}", entry.content_rect().height().round()));
                }}
            >
                {(0..rows.get()).map(|i| jsx! {
                    <div key={i} id={format!("row-{i}")} style={&row}>{i}<button type="button">"b"</button></div>
                }).collect::<Vec<_>>()}
            </Scroller>
        </div>
    }
}
