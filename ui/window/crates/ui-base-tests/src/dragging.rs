// SPDX-License-Identifier: AGPL-3.0-or-later

//! `oracle/dragging.tsx` has the same pages with react-dnd itself; both must tell the same story.

mod panes;
mod popouts;

use crate::log;
use std::fmt::Display;
use std::rc::Rc;
use ui_base::dnd::*;
use view::prelude::*;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn keyboard_active() -> bool {
    is_keyboard_drag_active()
}

fn say(line: String) {
    log(line + "\n");
}
fn or<T: Display>(value: Option<T>) -> String {
    value.map_or("-".into(), |value| value.to_string())
}
fn at(offset: Option<XYCoord>) -> String {
    or(offset.map(|offset| format!("{},{}", offset.x, offset.y)))
}

struct Thing {
    id: Str,
}
struct On(Str);

/// Everything a monitor can be asked.
fn all(m: &DragDropMonitor) -> String {
    let result = m.get_drop_result().map(|result| {
        let on = result.value.and_then(|value| value.downcast::<On>().ok()).map(|on| on.0.clone());
        format!("{}:{}", or(result.drop_effect), or(on))
    });
    [
        or(m.get_item_type()),
        or(m.get_item_as::<Thing>().map(|thing| thing.id.clone())),
        m.did_drop().to_string(),
        or(result),
        at(m.get_client_offset()),
        at(m.get_initial_client_offset()),
        at(m.get_initial_source_client_offset()),
        at(m.get_source_client_offset()),
        at(m.get_difference_from_initial_offset()),
    ]
    .join(" ")
}
fn target(m: &DropTargetMonitor) -> String {
    format!("over={} shallow={} can={} {}", m.is_over(), m.is_over_shallow(), m.can_drop(), all(m))
}
fn source(m: &DragSourceMonitor) -> String {
    format!("dragging={} can={} {}", m.is_dragging(), m.can_drag(), all(m))
}

#[derive(Clone, Copy, PartialEq)]
enum Preview {
    None,
    Empty,
    Late,
}

#[component]
fn Box(
    id: Str,
    #[default("box")] kind: ItemType,
    #[default(&["box"][..])] accept: &'static [ItemType],
    locked: bool,
    refuse: Option<Str>,
    silent: bool,
    #[default(Preview::None)] preview: Preview,
    children: Node,
    gone: Option<Callback>,
    tag: Option<Str>,
) -> Node {
    let hovers = use_state(|| 0);
    let how = preview;
    let (state, drag_ref, preview) = use_drag((id.clone(), kind, locked, gone.clone()), || {
        DragSpec::new(kind)
            .item_with(with!((id) move |m| {
                say(format!("begin {id} {}", source(m)));
                if let Some(gone) = gone.clone() {
                    view::set_timeout(50, move || gone.run());
                }
                Rc::new(Thing { id: id.clone() })
            }))
            .can_drag_with(with!((id) move |_| {
                say(format!("canDrag {id}"));
                !locked
            }))
            .end(with!((id) move |item, m| say(format!("end {id} {} {} {}", item.id, m.is_dragging(), all(m)))))
            .collect(|m| (m.is_dragging(), m.get_item_type()))
    });
    let seen = hovers.get();
    let (over, drop_ref) = use_drop((id.clone(), refuse.clone(), silent, seen), || {
        DropSpec::new(accept)
            .can_drop(move |item: Rc<Thing>, _| Some(&item.id) != refuse.as_ref())
            .hover(with!((id) move |item, m| {
                say(format!("hover {id} {} {seen} {}", item.id, target(m)));
                hovers.update(|n| *n = (*n + 1) % 3);
            }))
            .drop(with!((id) move |item, m| {
                say(format!("drop {id} {} {}", item.id, target(m)));
                (!silent).then(|| On(id.clone()))
            }))
            .collect(|m| (m.is_over(), m.is_over_shallow(), m.can_drop()))
    });
    say(format!("render {id} {} {} {} {} {} {seen}", state.0, or(state.1), over.0, over.1, over.2));
    use_effect((preview.clone(), how), move || {
        if how != Preview::None {
            let options =
                DragPreviewOptions { capture_dragging_state: how == Preview::Empty, ..DragPreviewOptions::default() };
            preview.connect_with(&get_empty_image(), options);
        }
    });
    let refer = use_callback((drag_ref.clone(), drop_ref.clone()), move |node: Option<web::Element>| {
        drop_ref.call(node.clone());
        drag_ref.call(node);
    });
    let width = if children.is_empty() { "200px" } else { "400px" };
    jsx! {
        <div ref={refer} id={&id} className="box" data-dnd-name={tag} data-state={format!("{} {}", state.0, over.1)}
            style={style! { "padding" => "10px", "margin" => "4px", "min-height" => "20px", "width" => width, "background" => "#ddd" }}>
            {id}
            {children}
        </div>
    }
}

#[component]
fn Layer() -> Node {
    let seen = use_drag_layer(|m| format!("{} {} {}", m.is_dragging(), m.is_source_public(), all(m)));
    use_effect(seen.clone(), move || say(format!("layer {seen}")));
    Node::Empty
}

#[component]
fn Boxes() -> Node {
    jsx! {
        <>
            <Layer />
            <Box id="outer" kind="group" silent={true}>
                <Box id="a" />
                <Box id="b" preview={Preview::Empty} />
                <Box id="c" refuse="a" preview={Preview::Late} />
            </Box>
            <Box id="locked" locked={true} />
            <Box id="other" kind="card" accept={&["card", "box"][..]} tag="Other place" />
            <a href="#there" id="link" draggable="true">"link"</a>
        </>
    }
}

#[component]
fn Going() -> Node {
    let here = use_state(|| true);
    let gone = use_callback((), move |()| here.set(false));
    jsx! {
        <><Layer />{here.get().then(|| jsx! { <Box id="going" gone={gone} /> })}<Box id="stays" /></>
    }
}

#[component]
fn Files() -> Node {
    let (over, drop_ref) = use_drop((), || {
        DropSpec::new([NativeTypes::FILE])
            .drop(|item: Rc<NativeItem>, m| {
                let names: Vec<_> = item.files().iter().map(web::File::name).collect();
                say(format!("files {} {}", names.join(","), m.get_client_offset().map_or(0.0, |at| at.x)));
            })
            .collect(|m| m.is_over())
    });
    jsx! {
        <><Layer /><div id="files" ref={drop_ref} data-over={over} style={style! { "height" => "200px" }}>"files"</div></>
    }
}

#[component]
fn Row(n: i32) -> Node {
    let node = use_ref(|| None::<web::Element>);
    let rect = use_drag_target_rect(node);
    let ((), drop_ref) = use_drop(n, || {
        DropSpec::new(["box"]).hover(move |_: Rc<Thing>, m| {
            if let (Some(rect), Some(at)) = (rect.get(), m.get_client_offset()) {
                let zone = |threshold| resolve_vertical_drop_zone(at.y, (&rect).into(), threshold).as_str();
                say(format!("row {n} {} {} {}", rect.top().round(), zone(0.25), zone(0.5)));
            }
        })
    });
    let refer = use_callback(drop_ref.clone(), move |element: Option<web::Element>| {
        node.set(element.clone());
        drop_ref.call(element);
    });
    jsx! {
        <div ref={refer} id={format!("row{n}")} style={style! { "height" => "40px", "width" => "150px", "flex" => "none" }}>{n}</div>
    }
}

#[component]
fn Scrolling(axis: DragAutoScrollAxis) -> Node {
    let node = use_ref(|| None::<HtmlElement>);
    let dragging = use_drag_layer(|m| m.is_dragging());
    use_drag_auto_scroll(dragging, axis, use_callback((), move |()| node.get()));
    use_stale_drag_recovery(dragging);
    let display = (axis == DragAutoScrollAxis::Horizontal).then_some("flex");
    jsx! {
        <>
            <Box id="a" />
            <div id="scroll" ref={node}
                style={style! { "height" => "300px", "width" => "300px", "overflow" => "auto", "display" => display }}>
                {(0..30).map(|n| jsx! { <Row key={n} n={n} /> }).collect::<Vec<_>>()}
            </div>
        </>
    }
}

pub fn page(name: &str) -> Option<Node> {
    Some(match name {
        "mouse" | "keyboard" => jsx! { <DndContext><Boxes /></DndContext> },
        "going" => jsx! { <DndContext><Going /></DndContext> },
        "files" => jsx! { <DndContext><Files /></DndContext> },
        "only_html5" => jsx! { <DndProvider backend={HTML5_BACKEND}><Boxes /></DndProvider> },
        "scroll_down" => jsx! { <DndContext><Scrolling axis={DragAutoScrollAxis::Vertical} /></DndContext> },
        "scroll_across" => jsx! { <DndContext><Scrolling axis={DragAutoScrollAxis::Horizontal} /></DndContext> },
        _ => return panes::page(name).or_else(|| popouts::page(name)),
    })
}
