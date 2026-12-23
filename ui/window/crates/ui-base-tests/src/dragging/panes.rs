// SPDX-License-Identifier: AGPL-3.0-or-later

//! `oracle/dragging_panes.tsx` has the same pages with the present window's own code.

use super::say;
use ui_base::floating::Placement;
use ui_base::panes::*;
use ui_base::popover::*;
use ui_base::state::sidebar_width::sidebar_width;
use view::prelude::*;
use wasm_bindgen::prelude::*;

#[component]
fn Pane(snap: bool) -> Node {
    let node = use_ref(|| None::<HtmlElement>);
    let pane = use_resizable_pane(
        node,
        UseResizablePaneOptions {
            storage_key: "pane",
            default_size: PaneSize { width: 300.0, height: 200.0 },
            min_size: PaneSize { width: 120.0, height: 90.0 },
            width_snap: snap.then_some(ResizablePaneWidthSnap { step: 40.0, offset: 13.0 }),
            viewport_padding: RESIZABLE_PANE_DEFAULT_VIEWPORT_PADDING,
            resizing_class_name: "is-resizing",
            cursor_property: "--pane-cursor",
        },
    );
    let size = pane.size();
    let label = |edge: ResizeEdge| format!("Pull {}", edge.as_str()).into();
    jsx! {
        <>
            <div ref={node} id="pane" data-edge={pane.resize_edge().map_or("none", ResizeEdge::as_str)}
                style={style! { "position" => "absolute", "left" => "400px", "top" => "250px", "box-sizing" => "border-box",
                    "width" => px(size.width), "height" => px(size.height) }}>
                <ResizablePaneHandles pane={pane} label={label as fn(ResizeEdge) -> Str} />
            </div>
            <button type="button" id="reset" onClick={move || pane.reset_size()}>"reset"</button>
        </>
    }
}

fn in_popout(placement: Option<Placement>, children: Node) -> Node {
    let begin = Callback::new(|()| {
        say("begin".into());
        PopoutResizePositionSession {
            update_offset: Callback::new(|at: PopoutResizePositionOffset| say(format!("move {} {}", at.x, at.y))),
            finish: Callback::new(|at: PopoutResizePositionOffset| say(format!("finish {} {}", at.x, at.y))),
        }
    });
    POPOUT_RESIZE_POSITION_CONTEXT.provide(Some(PopoutResizePositionController { begin, placement }), children)
}

#[component]
fn Floating() -> Node {
    let corner = use_state(|| Corner::TopLeft);
    let start = |(edge, e): (ResizeEdge, PointerEvent)| say(format!("start {} {}", edge.as_str(), e.client_x()));
    jsx! {
        <div id="floating" onDoubleClick={|| say("outside".into())} style={style! {
            "position" => "absolute", "left" => "100px", "top" => "100px", "width" => "300px", "height" => "200px" }}>
            <FloatingPaneResizeHandles label="Resize" gripCorner={corner.get()} onResizeStart={start}
                onGripKeyDown={|e: KeyboardEvent| say(format!("key {}", e.key()))}
                onGripDoubleClick={move |_: MouseEvent| {
                    say("double".into());
                    corner.set(Corner::BottomRight);
                }} />
        </div>
    }
}

#[component]
fn Side() -> Node {
    let width = use_state(|| 300.0);
    let resize = move |to: f64| {
        say(format!("side {to}"));
        width.set(to);
    };
    jsx! {
        <div style={style! { "position" => "absolute", "right" => "0px", "top" => "0px", "height" => "300px",
            "max-width" => "400px", "width" => px(width.get()) }}>
            <SidePanelResizeHandle width={width.get()} onResize={resize} data-flx="test.side" />
        </div>
    }
}

#[component]
fn Sidebar() -> Node {
    let width = sidebar_width().width().unwrap_or(270.0);
    jsx! {
        <div id="frame" data-css={sidebar_width().css_value().unwrap_or("none".into())}
            style={style! { "position" => "relative", "height" => "300px", "width" => px(width) }}>
            <SidebarResizeHandle />
        </div>
    }
}

pub fn page(name: &str) -> Option<Node> {
    Some(match name {
        "pane" => in_popout(None, jsx! { <Pane /> }),
        "pane_snaps" => in_popout(Some(Placement::BOTTOM_END), jsx! { <Pane snap={true} /> }),
        "pane_floats" => jsx! { <Floating /> },
        "pane_side" => jsx! { <Side /> },
        "pane_sidebar" => jsx! { <Sidebar /> },
        _ => return None,
    })
}

#[wasm_bindgen]
pub fn numbers(n: Vec<f64>) -> Vec<f64> {
    let n: [f64; 16] = n.try_into().expect("16 numbers");
    let edge = ResizeEdge::ALL[(n[0] * 8.0) as usize];
    let viewport = PaneSize { width: n[1] * 1500.0, height: n[2] * 900.0 };
    let geometry = FloatingPaneGeometry {
        viewport,
        edge_padding: n[3] * 30.0,
        top_inset: n[4] * 40.0,
        aspect_ratio: n[5] * 3.0,
        min_width: n[6] * 300.0,
        max_width: n[7] * 900.0,
    };
    let (x, y, width) = (n[8] * 1500.0 - 200.0, n[9] * 900.0 - 100.0, n[10] * 900.0);
    let (pointer_start_x, pointer_start_y) = (n[11] * 500.0, n[12] * 500.0);
    let bounds = get_drag_bounds(&geometry, width);
    let start = ResizeStart {
        edge,
        start_width: width,
        pointer_start_x,
        pointer_start_y,
        pane_start_x: n[13] * 900.0,
        pane_start_y: n[14] * 500.0,
    };
    let resized = compute_resize(&start, x, y, &geometry);
    let rect = FreeResizeRect { x: n[13] * 900.0, y: n[14] * 500.0, width, height: n[15] * 500.0 };
    let free = compute_free_resize(
        &FreeResizeStart { edge, pointer_start_x, pointer_start_y, rect },
        x,
        y,
        &FreeResizeBounds { left: 10.0, top: 20.0, right: viewport.width, bottom: viewport.height },
        PaneSize { width: 80.0, height: 60.0 },
    );
    let velocity = Point { x: n[11] * 2000.0 - 1000.0, y: n[12] * 2000.0 - 1000.0 };
    let options = FlingOptions { lookahead_seconds: 0.2, strong_velocity: 700.0, axis_velocity_floor: 250.0 };
    let corner = pick_corner_for_fling(Point { x, y }, velocity, &bounds, &options);
    let corners = [Corner::TopLeft, Corner::TopRight, Corner::BottomRight, Corner::BottomLeft];
    let mut all = vec![
        clamp_width(width, &geometry),
        bounds.min_x,
        bounds.max_x,
        bounds.min_y,
        bounds.max_y,
        resized.width,
        resized.offset.x,
        resized.offset.y,
        free.x,
        free.y,
        free.width,
        free.height,
        corners.iter().position(|other| *other == corner).map_or(-1.0, |place| place as f64),
    ];
    for corner in corners {
        let at = get_corner_point(corner, &bounds);
        all.extend([at.x, at.y]);
    }
    all
}
