// SPDX-License-Identifier: AGPL-3.0-or-later

use super::use_commands;
use ui_base::scroller::{use_scroller, Glide, Scroller};
use ui_base::virtual_list::{use_virtualizer, VirtualizerOptions};
use view::prelude::*;

/// As `DiscoveryPage` uses it; rows are 30 to 90 pixels high and guessed as 50.
#[component]
pub fn VirtualPage() -> Node {
    let scroller = use_scroller();
    let count = use_state(|| 200usize);
    let grown = use_state(|| None::<usize>);
    use_commands(move |command, n| match command {
        "to" => scroller.scroll_to(n, Glide::JUMP),
        "count" => count.set(n as usize),
        "grow" => grown.set(Some(n as usize)),
        _ => {}
    });
    let rows = use_virtualizer(VirtualizerOptions {
        count: count.get(),
        get_scroll_element: Callback::new(move |()| scroller.viewport()),
        estimate_size: Callback::new(|_| 50.0),
        overscan: 3,
        scroll_margin: 100.0,
    });
    jsx! {
        <div style={style! { "width" => "300px", "height" => "300px" }}>
            <Scroller handle={scroller} className="mine">
                <div style={style! { "height" => "100px", "flex-shrink" => "0" }}>"above"</div>
                <div id="list" style={style! { "height" => px(rows.total_size()), "position" => "relative", "flex-shrink" => "0" }}>
                    {rows.items().iter().map(|row| {
                        let height = if grown.get() == Some(row.index) { 200 } else { 30 + row.index * 37 % 61 };
                        jsx! {
                            <div key={row.index} ref={rows.measure_element()} data-index={row.index} style={style! {
                                "position" => "absolute", "top" => "0px", "height" => px(height as f64),
                                "transform" => format!("translateY({}px)", row.start - 100.0),
                            }}>{row.index}</div>
                        }
                    }).collect::<Vec<_>>()}
                </div>
                <div style={style! { "height" => "70px", "flex-shrink" => "0" }}>"below"</div>
            </Scroller>
        </div>
    }
}
