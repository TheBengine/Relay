// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/guilds_layout/GuildRailLayoutAnimation.tsx

//! The rows glide to their new places when a direct message comes or goes above them.

use js_sys::{Array, Function, Object, Reflect};
use rustc_hash::FxHashMap;
use ui::utils::later;
use view::prelude::*;
use view::web::Animation;

fn object<'a>(entries: impl IntoIterator<Item = (&'a str, JsValue)>) -> Object {
    let object = Object::new();
    for (name, value) in entries {
        let _ = Reflect::set(&object, &name.into(), &value);
    }
    object
}

/// `node.animate([{property: from}, {property: to}], ...)`, or nothing where the browser has none.
fn animate(node: &HtmlElement, property: &str, from: &str, to: &str, removing: bool) -> Option<Animation> {
    let animate: Function = Reflect::get(node, &"animate".into()).ok()?.dyn_into().ok()?;
    let frames = Array::of2(&object([(property, from.into())]), &object([(property, to.into())]));
    let (duration, easing) = if removing {
        (200, "cubic-bezier(0.645, 0.045, 0.355, 1)")
    } else {
        (260, "cubic-bezier(0.165, 0.84, 0.44, 1)")
    };
    let options = object([("duration", duration.into()), ("easing", easing.into()), ("fill", "both".into())]);
    animate.call2(node, &frames, &options).ok().map(JsCast::unchecked_into)
}

/// Danish and English are written from left to right; the source mirrors this otherwise.
pub const GUILD_RAIL_DM_CLOSED_TRANSFORM: &str = "translateX(-88px)";
pub const GUILD_RAIL_DM_OPEN_TRANSFORM: &str = "translateX(0px)";

fn animate_guild_rail_offset(node: &HtmlElement, offset: f64, removing: bool) -> Option<Animation> {
    if !offset.is_finite() || offset.abs() < 0.01 {
        return None;
    }
    animate(node, "translate", &format!("0px {offset}px"), "0px 0px", removing)
}

pub fn animate_guild_rail_dm(node: &HtmlElement, removing: bool, from: Option<&str>) -> Option<Animation> {
    let (start, end) = if removing {
        (GUILD_RAIL_DM_OPEN_TRANSFORM, GUILD_RAIL_DM_CLOSED_TRANSFORM)
    } else {
        (GUILD_RAIL_DM_CLOSED_TRANSFORM, GUILD_RAIL_DM_OPEN_TRANSFORM)
    };
    animate(node, "transform", from.unwrap_or(start), end, removing)
}

/// The animation an element is in, let go of when it is done.
#[derive(Clone, Copy)]
pub struct RunningAnimation(Ref<Option<(Animation, Listener)>>);

pub fn use_running_animation() -> RunningAnimation {
    RunningAnimation(use_ref(|| None))
}

impl RunningAnimation {
    pub fn start(self, animation: Animation, finished: impl Fn() + 'static) {
        let done = Listener::new(&animation, "finish", move |_: web::Event| {
            self.cancel();
            finished();
        });
        self.0.set(Some((animation, done)));
    }

    pub fn is_running(self) -> bool {
        self.0.with(Option::is_some)
    }

    pub fn cancel(self) {
        if let Some((animation, done)) = self.0.take() {
            animation.cancel();
            // This may be the listener's own call.
            later(done);
        }
    }

    fn is(self, state: &str) -> Option<Animation> {
        let animation = self.0.with(|running| running.as_ref().map(|(animation, _)| animation.clone()))?;
        let play_state = Reflect::get(&animation, &"playState".into()).ok()?.as_string()?;
        (play_state == state).then_some(animation)
    }

    pub fn pause(self) {
        if let Some(animation) = self.is("running") {
            let _ = animation.pause();
        }
    }

    pub fn resume(self) {
        if let Some(animation) = self.is("paused") {
            let _ = animation.play();
        }
    }
}

/// Where the rows were before the revision that is being drawn. React's `getSnapshotBeforeUpdate`
/// asks each row just before the page changes; here the list asks for all while it is drawn.
#[derive(Clone, Copy, PartialEq)]
pub struct GuildRail {
    rows: Ref<FxHashMap<Str, HtmlElement>>,
    tops: Ref<FxHashMap<Str, f64>>,
}

pub fn use_guild_rail(layout_revision: &Str, reduced_motion: bool) -> GuildRail {
    let rail = GuildRail { rows: use_ref(FxHashMap::default), tops: use_ref(FxHashMap::default) };
    let drawn = use_ref(|| layout_revision.clone());
    if drawn.with(|drawn| drawn != layout_revision) {
        drawn.set(layout_revision.clone());
        let top = |(key, node): (&Str, &HtmlElement)| (key.clone(), node.get_bounding_client_rect().top());
        rail.tops.set(if reduced_motion {
            FxHashMap::default()
        } else {
            rail.rows.with(|rows| rows.iter().map(top).collect())
        });
    }
    rail
}

#[component]
pub fn GuildRailLayoutItem(
    rail: GuildRail,
    row_key: Str,
    layout_revision: Str,
    paused: bool,
    reduced_motion: bool,
    removing: bool,
    children: Node,
    #[rest] rest: Attrs,
) -> Node {
    let node = use_ref(|| None::<HtmlElement>);
    let animation = use_running_animation();
    let drawn = use_ref(|| None::<(Str, bool)>);
    use_layout_effect(
        row_key.clone(),
        with!((row_key) move || {
            if let Some(node) = node.get() {
                rail.rows.update(|rows| rows.insert(row_key.clone(), node));
            }
            move || {
                rail.rows.update(|rows| rows.remove(&row_key));
            }
        }),
    );
    use_layout_effect(Always, move || {
        let Some((previous_revision, was_paused)) = drawn.replace(Some((layout_revision.clone(), paused))) else {
            return;
        };
        if reduced_motion {
            animation.cancel();
            return;
        }
        let top = rail.tops.with(|tops| tops.get(&row_key).copied()).filter(|_| previous_revision != layout_revision);
        if let (Some(top), Some(node)) = (top, node.get()) {
            animation.cancel();
            let offset = top - node.get_bounding_client_rect().top();
            if let Some(started) = animate_guild_rail_offset(&node, offset, removing) {
                animation.start(started, || ());
            }
        }
        if paused {
            animation.pause();
        } else if was_paused {
            animation.resume();
        }
    });
    use_layout_effect((), move || move || animation.cancel());
    jsx! {
        <div ref={node} data-flx="app.guilds-layout.guild-rail-layout-animation.div" {..rest}>{children}</div>
    }
}
