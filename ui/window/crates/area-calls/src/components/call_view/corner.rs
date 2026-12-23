// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/{VoiceCallCornerControls.tsx, useVoiceCallCornerLift.ts}, without the button for
// a window of its own, which Relay does not have

use base::tr;
use icons::{CornersInIcon, CornersOutIcon, Weight};
use shared::ChannelHeaderIcon;
use std::cell::RefCell;
use std::rc::Rc;
use view::prelude::*;
use view::MutationWatch;

const CORNER_GAP_PX: f64 = 4.0;
const CORNER_STACK_GAP_PX: f64 = 8.0;

#[component]
pub fn VoiceCallCornerControls(
    wrap_class_name: Str,
    button_class_name: Option<Str>,
    shows_fullscreen: bool,
    is_fullscreen: bool,
    on_toggle_fullscreen: Callback,
) -> Node {
    let label = if is_fullscreen { tr!("Exit fullscreen") } else { tr!("Enter fullscreen") };
    jsx! {
        <div className={wrap_class_name} data-voice-call-corner="true" data-flx="voice.voice-call-corner-controls.wrap">
            {shows_fullscreen.then(|| jsx! {
                <ChannelHeaderIcon icon={if is_fullscreen { CornersInIcon::ICON } else { CornersOutIcon::ICON }} iconWeight={Weight::Fill}
                    label={label} className={button_class_name} isSelected={is_fullscreen}
                    onClick={move |_: MouseEvent| on_toggle_fullscreen.run()}
                    data-flx="voice.voice-call-corner-controls.channel-header-icon.toggle-fullscreen" />
            })}
        </div>
    }
}

/// Left, right, height.
type Extent = (f64, f64, f64);

fn corner_lift(bar: Option<Extent>, corners: &[Extent]) -> f64 {
    let Some((left, right, height)) = bar.filter(|(left, right, _)| right > left) else { return 0.0 };
    let is_crowded = corners
        .iter()
        .any(|(corner_left, corner_right, _)| {
            corner_right > corner_left && *corner_left < right + CORNER_GAP_PX && left - CORNER_GAP_PX < *corner_right
        });
    if is_crowded { (height + CORNER_STACK_GAP_PX).ceil() } else { 0.0 }
}

fn owned(root: &HtmlElement, selector: &str) -> Vec<web::Element> {
    let Ok(all) = root.query_selector_all(selector) else { return Vec::new() };
    (0..all.length())
        .filter_map(|index| all.item(index)?.dyn_into::<web::Element>().ok())
        .filter(|element| element.closest("[data-voice-call-root]").ok().flatten().as_ref() == Some(root.as_ref()))
        .collect()
}
fn extent(element: &web::Element) -> Extent {
    let rect = element.get_bounding_client_rect();
    (rect.left(), rect.right(), rect.height())
}

#[derive(Default)]
struct Lifting {
    observed: Vec<web::Element>,
    resized: Option<ResizeWatch>,
    frame: Option<Frame>,
}

fn schedule(lifting: &Rc<RefCell<Lifting>>, root: &HtmlElement, lift: State<f64>) {
    if lifting.borrow().frame.is_some() {
        return;
    }
    let (own, root) = (lifting.clone(), root.clone());
    let frame = Frame::next(move |_| {
        own.borrow_mut().frame = None;
        measure(&own, &root, lift);
    });
    lifting.borrow_mut().frame = Some(frame);
}

fn measure(lifting: &Rc<RefCell<Lifting>>, root: &HtmlElement, lift: State<f64>) {
    let bar = owned(root, "[data-voice-call-control-bar]").into_iter().next();
    let corners = owned(root, "[data-voice-call-corner]");
    let mut targets = vec![root.clone().into()];
    targets.extend(bar.clone());
    targets.extend(corners.iter().cloned());
    if lifting.borrow().observed != targets {
        let (own, root) = (lifting.clone(), root.clone());
        let watch = ResizeWatch::new(&targets.iter().collect::<Vec<_>>(), move |_| schedule(&own, &root, lift));
        let mut lifting = lifting.borrow_mut();
        lifting.observed = targets;
        lifting.resized = Some(watch);
    }
    lift.set(corner_lift(bar.as_ref().map(extent), &corners.iter().map(extent).collect::<Vec<_>>()));
}

/// How far the corners move up so that the control bar does not cover them.
pub fn use_voice_call_corner_lift(root: Ref<Option<HtmlElement>>) -> f64 {
    let lift = use_state(|| 0.0);
    use_layout_effect((), move || {
        let root = root.get()?;
        let lifting = Rc::new(RefCell::new(Lifting::default()));
        let init = web::MutationObserverInit::new();
        init.set_child_list(true);
        init.set_subtree(true);
        let changed = MutationWatch::new(&root, &init, with!((lifting, root) move |_| schedule(&lifting, &root, lift)));
        measure(&lifting, &root, lift);
        Some(move || {
            drop(changed);
            // The watch holds this very thing.
            let ended = std::mem::take(&mut *lifting.borrow_mut());
            drop(ended);
        })
    });
    lift.get()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_rise_above_a_wide_bar() {
        assert_eq!(corner_lift(None, &[(0.0, 40.0, 40.0)]), 0.0);
        assert_eq!(corner_lift(Some((100.0, 400.0, 55.5)), &[(0.0, 40.0, 40.0), (460.0, 500.0, 40.0)]), 0.0);
        assert_eq!(corner_lift(Some((100.0, 400.0, 55.5)), &[(403.0, 440.0, 40.0)]), 64.0);
        assert_eq!(corner_lift(Some((100.0, 400.0, 55.5)), &[(100.0, 100.0, 0.0)]), 0.0);
    }
}
