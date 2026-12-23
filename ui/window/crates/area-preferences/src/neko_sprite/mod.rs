// SPDX-License-Identifier: AGPL-3.0-or-later AND MIT
// SPDX-FileCopyrightText: 2022 adryd
// From fluxer_app/src/features/accessibility/components/NekoSprite.tsx

//! The cat that runs after the pointer. It can be petted and thrown.

mod motion;

use css::NekoSprite as styles;
use motion::*;
use state::slots;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use ui_base::accessibility::accessibility;
use ui_base::hooks::native_titlebar_inset;
use view::prelude::*;
use wasm_bindgen::JsCast;

/// The present window's own file (neko.png, MIT, adryd).
const PICTURE: &str = "url(/assets/08ca0638966e159a.png)";
const NEKO_CELL: f64 = 32.0;
const NEKO_SPEED: f64 = 10.0;
const FRAME_INTERVAL: f64 = 100.0;
const IDLE_DISTANCE: f64 = 48.0;
const DRAG_THRESHOLD: f64 = 6.0;
const STOP_SPEED: f64 = 0.02;
const MIN_FLING_SPEED: f64 = 0.05;
const MAX_FRAME_DT: f64 = 32.0;
const SULK_CHANCE: f64 = 0.4;
const HEAVY_SPEED: f64 = 1.5;
const SQUISH_WINDUP_MS: f64 = 120.0;
const SQUISH_SMALL_HOLD_MS: f64 = 200.0;
const SQUISH_LARGE_HOLD_MS: f64 = 350.0;
const SLOW_EXIT_MS: f64 = 120.0;
const MAX_DRAG_SAMPLES: usize = 5;

struct Smash {
    surface: Surface,
    mirror: bool,
    heavy: bool,
    impact_at: Option<f64>,
}
struct Drag {
    pointer: i32,
    from: (f64, f64),
    /// It has moved far enough not to be a tap.
    is_moving: bool,
    samples: Vec<DragSample>,
}
struct Cat {
    element: HtmlElement,
    at: (f64, f64),
    pointer: (f64, f64),
    inset: f64,
    steps: usize,
    idle_time: u32,
    idle_animation: Option<&'static str>,
    idle_frame: usize,
    last_tick: Option<f64>,
    last_step: f64,
    velocity: Velocity,
    is_flying: bool,
    /// It was thrown, and stays where it landed.
    has_flown: bool,
    did_bounce: bool,
    smash: Option<Smash>,
    slow_release: Option<(f64, f64)>,
    drag: Option<Drag>,
    /// The frame of sulking, and for how many ticks yet.
    sulking: VecDeque<(usize, u32)>,
}

fn window_size() -> (f64, f64) {
    let number = |value: Result<wasm_bindgen::JsValue, _>| value.ok().and_then(|value| value.as_f64()).unwrap_or(0.0);
    (number(dom::window().inner_width()), number(dom::window().inner_height()))
}

impl Cat {
    fn new(element: HtmlElement) -> Self {
        let (width, height) = window_size();
        let mut cat = Cat {
            element,
            at: (width - 48.0, height - 96.0),
            pointer: (0.0, 0.0),
            inset: native_titlebar_inset(&dom::document()),
            steps: 0,
            idle_time: 0,
            idle_animation: None,
            idle_frame: 0,
            last_tick: None,
            last_step: 0.0,
            velocity: Velocity::default(),
            is_flying: false,
            has_flown: false,
            did_bounce: false,
            smash: None,
            slow_release: None,
            drag: None,
            sulking: VecDeque::new(),
        };
        cat.move_to(cat.at);
        cat.pointer = cat.at;
        cat.set_sprite("idle", 0);
        cat
    }

    fn bounds(&self) -> Bounds {
        let (width, height) = window_size();
        let min_y = self.inset + NEKO_HALF;
        Bounds { min_x: NEKO_HALF, max_x: (width - NEKO_HALF).max(NEKO_HALF), min_y, max_y: (height - NEKO_HALF).max(min_y) }
    }

    fn style(&self, name: &str, value: &str) {
        let _ = self.element.style().set_property(name, value);
    }
    fn set_sprite(&self, name: &str, frame: usize) {
        let all = sprites(name);
        let (x, y) = all[frame % all.len()];
        self.style("background-position", &format!("{}px {}px", x * NEKO_CELL as i32, y * NEKO_CELL as i32));
    }
    fn set_mirrored(&self, mirror: bool) {
        self.style("transform", if mirror { "scaleX(-1)" } else { "" });
    }
    fn move_to(&mut self, (x, y): (f64, f64)) {
        let bounds = self.bounds();
        self.at = (clamp(x, bounds.min_x, bounds.max_x), clamp(y, bounds.min_y, bounds.max_y));
        self.style("left", &format!("{}px", self.at.0 - NEKO_HALF));
        self.style("top", &format!("{}px", self.at.1 - NEKO_HALF));
    }

    fn reset_idle(&mut self) {
        self.idle_animation = None;
        self.idle_frame = 0;
    }

    fn idle(&mut self) {
        self.idle_time += 1;
        if self.idle_time > 10 && js_sys::Math::random() < 0.005 && self.idle_animation.is_none() {
            let ((width, height), (x, y)) = (window_size(), self.at);
            let near = [
                (true, "sleeping"),
                (true, "scratchSelf"),
                (x < NEKO_CELL, "scratchWallW"),
                (y < self.inset + NEKO_CELL, "scratchWallN"),
                (x > width - NEKO_CELL, "scratchWallE"),
                (y > height - NEKO_CELL, "scratchWallS"),
            ];
            let available: Vec<_> = near.into_iter().filter(|(fits, _)| *fits).map(|(_, name)| name).collect();
            self.idle_animation = available.get((js_sys::Math::random() * available.len() as f64) as usize).copied();
        }
        let frame = self.idle_frame;
        let is_over = match self.idle_animation {
            None => return self.set_sprite("idle", 0),
            Some("sleeping") if frame < 8 => {
                self.set_sprite("tired", 0);
                false
            }
            Some("sleeping") => {
                self.set_sprite("sleeping", frame / 4);
                frame > 192
            }
            Some(name) => {
                self.set_sprite(name, frame);
                frame > 9
            }
        };
        if is_over {
            self.reset_idle();
        }
        self.idle_frame += 1;
    }

    /// One step towards the pointer.
    fn step(&mut self) {
        if accessibility().keep_neko_still() {
            return self.idle();
        }
        self.steps += 1;
        let (x, y) = (self.at.0 - self.pointer.0, self.at.1 - self.pointer.1);
        let distance = x.hypot(y);
        if distance < IDLE_DISTANCE {
            return self.idle();
        }
        self.reset_idle();
        if self.idle_time > 1 {
            self.set_sprite("alert", 0);
            self.idle_time = self.idle_time.min(7) - 1;
            return;
        }
        let one_of = |part: f64, over: &'static str, under: &'static str| match part {
            part if part > 0.5 => over,
            part if part < -0.5 => under,
            _ => "",
        };
        self.set_sprite(&format!("{}{}", one_of(y / distance, "N", "S"), one_of(x / distance, "W", "E")), self.steps);
        self.move_to((self.at.0 - x / distance * NEKO_SPEED, self.at.1 - y / distance * NEKO_SPEED));
    }

    fn draw_flying(&self) {
        let Velocity { x, y } = self.velocity;
        self.set_mirrored(false);
        let name = match (x.abs() > y.abs(), x > 0.0, y > 0.0) {
            (true, true, _) => "lookE",
            (true, false, _) => "lookW",
            (false, _, true) => "lookS",
            (false, _, false) => "lookN",
        };
        self.set_sprite(name, 0);
    }

    /// Flat against a wall; false if it is not, or no longer.
    fn draw_smash(&mut self, now: f64) -> bool {
        let Some(smash) = &self.smash else { return false };
        let hold = if smash.heavy { SQUISH_LARGE_HOLD_MS } else { SQUISH_SMALL_HOLD_MS };
        if smash.impact_at.is_some_and(|at| now - at >= hold) {
            self.smash = None;
            return false;
        }
        self.set_sprite(smash.surface.squish(smash.heavy && smash.impact_at.is_some()), 0);
        self.set_mirrored(smash.mirror);
        true
    }

    fn fly(&mut self, now: f64, elapsed: f64) {
        let bounds = self.bounds();
        let prediction = predict_wall_hit(self.at, self.velocity, bounds);
        let time_to_wall = prediction.map_or(f64::INFINITY, |hit| hit.time_to_impact_ms);
        let mut time_scale = 1.0;
        if let Some((from, started_at)) = self.slow_release {
            let progress = clamp((now - started_at) / SLOW_EXIT_MS, 0.0, 1.0);
            time_scale = from + (1.0 - from) * progress;
            if progress >= 1.0 {
                self.slow_release = None;
            }
        }
        let time_scale = approach_time_scale(time_to_wall).min(time_scale);
        let time = elapsed.min(MAX_FRAME_DT) * time_scale;
        if let Some(hit) = prediction.filter(|_| self.smash.is_none() && self.velocity.speed() >= HEAVY_SPEED) {
            if time_to_wall / time_scale <= SQUISH_WINDUP_MS {
                self.smash = Some(Smash { surface: hit.surface, mirror: hit.mirror, heavy: true, impact_at: None });
            }
        }
        let left = decay(time);
        let impact = Velocity { x: self.velocity.x * left, y: self.velocity.y * left };
        let x = reflect_axis(self.at.0, impact.x, time, bounds.min_x, bounds.max_x);
        let y = reflect_axis(self.at.1, impact.y, time, bounds.min_y, bounds.max_y);
        self.velocity = Velocity { x: x.velocity, y: y.velocity };
        self.move_to((x.position, y.position));
        if x.wall.is_some() || y.wall.is_some() {
            self.did_bounce = true;
            if time_scale < 1.0 {
                self.slow_release = Some((time_scale, now));
            }
            let on_wall = x.wall.is_some() && (y.wall.is_none() || impact.x.abs() >= impact.y.abs());
            let surface = match y.wall {
                _ if on_wall => Surface::Wall,
                Some(Wall::Min) => Surface::Ceiling,
                _ => Surface::Floor,
            };
            let mirror = on_wall && x.wall == Some(Wall::Min);
            let heavy = self.smash.as_ref().map_or(impact.speed() >= HEAVY_SPEED, |smash| smash.heavy);
            self.smash = Some(Smash { surface, mirror, heavy, impact_at: Some(now) });
        }
        if self.velocity.speed() < STOP_SPEED {
            return self.land();
        }
        if !self.draw_smash(now) {
            self.draw_flying();
        }
    }

    fn land(&mut self) {
        self.is_flying = false;
        self.velocity = Velocity::default();
        self.has_flown = true;
        self.smash = None;
        let ticks = 10 + (js_sys::Math::random() * 22.0) as u32;
        if self.did_bounce && js_sys::Math::random() <= SULK_CHANCE {
            self.sulking.extend([(0, 4), (1, ticks)]);
        }
    }

    fn sulk(&mut self) -> bool {
        let Some((frame, ticks)) = self.sulking.front_mut() else { return false };
        let frame = *frame;
        *ticks -= 1;
        if *ticks == 0 {
            self.sulking.pop_front();
        }
        self.set_sprite("sulk", frame);
        self.set_mirrored(false);
        true
    }

    fn tick(&mut self, now: f64) {
        let inset = native_titlebar_inset(&dom::document());
        if inset != self.inset {
            self.inset = inset;
            self.move_to(self.at);
        }
        let elapsed = self.last_tick.replace(now).map_or(16.67, |last| now - last);
        if self.is_flying {
            self.fly(now, elapsed);
        }
        if now - self.last_step < FRAME_INTERVAL {
            return;
        }
        self.last_step = now;
        if self.sulk() {
        } else if self.drag.as_ref().is_some_and(|drag| drag.is_moving) {
            self.set_sprite("alert", 0);
        } else if self.is_flying {
            if self.smash.is_none() {
                self.draw_flying();
            }
        } else if accessibility().use_reduced_motion() {
            self.set_sprite("idle", 0);
        } else if self.has_flown {
            self.idle();
        } else {
            self.step();
        }
    }

    fn pointer_down(&mut self, event: &web::PointerEvent) {
        event.prevent_default();
        self.is_flying = false;
        self.has_flown = false;
        self.velocity = Velocity::default();
        self.sulking.clear();
        self.forget_walls();
        self.set_mirrored(false);
        let from = (f64::from(event.client_x()), f64::from(event.client_y()));
        self.drag = Some(Drag { pointer: event.pointer_id(), from, is_moving: false, samples: Vec::new() });
        let _ = self.element.set_pointer_capture(event.pointer_id());
    }

    fn forget_walls(&mut self) {
        self.smash = None;
        self.slow_release = None;
        self.did_bounce = false;
    }

    fn pointer_move(&mut self, event: &web::PointerEvent) {
        let (x, y) = (f64::from(event.client_x()), f64::from(event.client_y()));
        let Some(drag) = self.drag.as_mut().filter(|drag| drag.pointer == event.pointer_id()) else { return };
        if !drag.is_moving && (x - drag.from.0).hypot(y - drag.from.1) <= DRAG_THRESHOLD {
            return;
        }
        let starts = !std::mem::replace(&mut drag.is_moving, true);
        drag.samples.push(DragSample { x, y, at: event.time_stamp() });
        if drag.samples.len() > MAX_DRAG_SAMPLES {
            drag.samples.remove(0);
        }
        if starts {
            self.reset_idle();
            self.idle_time = 0;
        }
        self.move_to((x, y));
        self.pointer = self.at;
    }

    /// `is_tap`: let go, not taken away.
    fn end_drag(&mut self, event: &web::PointerEvent, is_tap: bool) {
        let Some(drag) = self.drag.take_if(|drag| drag.pointer == event.pointer_id()) else { return };
        if self.element.has_pointer_capture(event.pointer_id()) {
            let _ = self.element.release_pointer_capture(event.pointer_id());
        }
        if is_tap && !drag.is_moving {
            self.pet();
        }
        let is_thrown = drag.is_moving && !accessibility().use_reduced_motion();
        self.velocity = if is_thrown { fling_velocity(&drag.samples, event.time_stamp()) } else { Velocity::default() };
        self.is_flying = self.velocity.speed() > MIN_FLING_SPEED;
        self.forget_walls();
    }

    fn pet(&mut self) {
        self.idle_time = 0;
        self.reset_idle();
        self.set_sprite("alert", 0);
        let Ok(heart) = dom::document().create_element("span") else { return };
        heart.set_class_name(styles::heart);
        heart.set_text_content(Some("♥"));
        let _ = heart.set_attribute("aria-hidden", "true");
        let _ = self.element.append_child(&heart);
        view::set_timeout(1500, move || heart.remove());
    }
}

type Shared = Rc<RefCell<Cat>>;

/// Everything here runs by itself; the listeners and the clock go when the cat does.
fn wake(element: HtmlElement) -> (Vec<Listener>, Frame) {
    let cat: Shared = Rc::new(RefCell::new(Cat::new(element.clone())));
    let on = |kind: &'static str, run: fn(&mut Cat, &web::PointerEvent)| {
        Listener::new(&element, kind, with!((cat) move |event: web::PointerEvent| run(&mut cat.borrow_mut(), &event)))
    };
    let follow = with!((cat) move |event: web::PointerEvent| {
        let mut cat = cat.borrow_mut();
        if !cat.drag.as_ref().is_some_and(|drag| drag.is_moving) {
            cat.pointer = (f64::from(event.client_x()), f64::from(event.client_y()));
        }
    });
    let resized = with!((cat) move |_: web::Event| {
        let mut cat = cat.borrow_mut();
        let at = cat.at;
        cat.move_to(at);
    });
    let listeners = vec![
        Listener::with(&dom::document(), "pointermove", Listen::PASSIVE, follow),
        on("pointerdown", Cat::pointer_down),
        on("pointermove", Cat::pointer_move),
        on("pointerup", |cat, event| cat.end_drag(event, true)),
        on("pointercancel", |cat, event| cat.end_drag(event, false)),
        Listener::new(&dom::window(), "resize", resized),
        Listener::new(&element, "animationend", |event: web::Event| {
            if let Some(heart) = event.target().and_then(|target| target.dyn_into::<web::Element>().ok()) {
                heart.remove();
            }
        }),
    ];
    let clock = Frame::each(move |now| {
        rx::untracked(|| cat.borrow_mut().tick(now));
        true
    });
    (listeners, clock)
}

#[component]
fn NekoEngine() -> Node {
    let element = use_ref(|| None::<HtmlElement>);
    use_effect((), move || element.get().map(wake));
    jsx! {
        <div ref={element} className={styles::neko} style={style! { "background-image" => PICTURE }} aria-hidden="true" data-neko-sprite=""
            data-flx="accessibility.neko-sprite.neko" />
    }
}

#[component]
fn NekoSprite() -> Node {
    if accessibility().show_neko() { jsx! { <NekoEngine /> } } else { Node::Empty }
}

pub fn register() {
    slots::NEKO.fill(|()| jsx! { <NekoSprite /> });
}
