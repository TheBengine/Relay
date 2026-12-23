// SPDX-License-Identifier: AGPL-3.0-or-later

//! The same scenes as in `oracle/moving.tsx`, which shows them with the original library.

use crate::log;
use ui_base::motion::{
    self, animate, use_is_present, use_motion_value, use_transform, AnimatePresence, Ease, MotionStyle, PresenceMode, Repeat,
    Transition, Val, Variants,
};
use ui_base::target;
use view::prelude::*;
use wasm_bindgen::prelude::*;

/// The step that the test asks for with the event `go`.
fn use_step() -> i32 {
    let step = use_state(|| 0);
    use_effect((), move || {
        Listener::new(&dom::window(), "go", move |event: web::CustomEvent| {
            step.set(event.detail().as_f64().unwrap_or(0.0) as i32);
        })
    });
    step.get()
}
fn boxed() -> Style {
    style! { "width" => px(60), "height" => px(40), "background" => "#334" }
}

#[component]
fn Tween() -> Node {
    jsx! {
        <motion::Div data-k="a" style={boxed()} initial={target! { "opacity" => 0, "y" => 12 }} animate={target! { "opacity" => 1, "y" => 0 }}
            transition={Transition::tween(0.25).ease([0.22, 1.0, 0.36, 1.0])}
            onAnimationStart={|| log("start")} onAnimationComplete={|| log("done")} />
    }
}

#[component]
fn Springs() -> Node {
    let on = use_step() == 1;
    let to = if on { target! { "x" => 200, "opacity" => 0.2, "scale" => 1.5 } } else { target! { "x" => 0, "opacity" => 1, "scale" => 1 } };
    jsx! { <motion::Div data-k="a" style={boxed()} initial={false} animate={to} transition={Transition::spring(400.0, 25.0).mass(0.8)} /> }
}

#[component]
fn Chosen() -> Node {
    let on = use_step() == 1;
    let to = if on {
        target! { "x" => 200, "opacity" => 0.2, "scale" => 0, "width" => 160, "rotate" => 90 }
    } else {
        target! { "x" => 0, "opacity" => 1, "scale" => 1, "width" => 60, "rotate" => 0 }
    };
    jsx! { <motion::Div data-k="a" style={boxed()} initial={false} animate={to} /> }
}

#[component]
fn OfOne() -> Node {
    let on = use_step() == 1;
    let to = if on {
        target! { "x" => 200, "opacity" => 0.2, "backgroundColor" => "#ff0000", "borderRadius" => "30%" }
    } else {
        target! { "x" => 0, "opacity" => 1, "backgroundColor" => "rgba(0, 0, 255, 0.5)", "borderRadius" => "50%" }
    };
    let how = Transition::tween(0.2).delay(0.05).of("opacity", Transition::tween(0.4).ease(Ease::Linear));
    jsx! { <motion::Div data-k="a" style={boxed()} initial={false} animate={to} transition={how} /> }
}

#[component]
fn Frames() -> Node {
    jsx! {
        <>
            <motion::Div data-k="a" style={boxed()} animate={target! { "x" => ["-100%", "333%"] }}
                transition={Transition::tween(0.4).ease(Ease::EaseInOut).repeat(f64::INFINITY)} />
            <motion::Div data-k="b" style={boxed()} animate={target! { "opacity" => [1.0, 0.3, 0.8] }}
                transition={Transition::tween(0.3).times(vec![0.0, 0.2, 1.0]).repeat(1.0).repeat_type(Repeat::Reverse)} />
            <motion::Div data-k="c" style={boxed()} animate={target! { "scale" => [1, 2, 1], "y" => [0, 10, 0] }} />
        </>
    }
}

#[component]
fn Height() -> Node {
    let to = if use_step() == 1 { target! { "height" => 0, "opacity" => 0 } } else { target! { "height" => "auto", "opacity" => 1 } };
    jsx! {
        <motion::Div data-k="a" style={style! { "overflow" => "hidden" }} initial={false} animate={to}
            transition={Transition::tween(0.25).ease(Ease::EaseOut)}>
            <div style={style! { "height" => px(130) }} />
        </motion::Div>
    }
}

#[component]
fn Gone() -> Node {
    log(if use_is_present() { "here" } else { "leaving" });
    Node::Empty
}

#[component]
fn Presence() -> Node {
    let step = use_step();
    let closed = target! { "height" => 0, "opacity" => 0 };
    jsx! {
        <AnimatePresence initial={false} onExitComplete={|| log("gone")}>
            {(step != 1).then(|| jsx! {
                <motion::Div key="a" data-k="a" style={style! { "overflow" => "hidden" }} initial={&closed}
                    animate={target! { "height" => "auto", "opacity" => 1 }} exit={&closed} transition={Transition::tween(0.2).ease(Ease::EaseOut)}>
                    <Gone /><div style={style! { "height" => px(90) }} />
                </motion::Div>
            })}
            <motion::P key="b" data-k="b">"b"</motion::P>
        </AnimatePresence>
    }
}

#[component]
fn Wait() -> Node {
    let step = use_step();
    jsx! {
        <AnimatePresence mode={PresenceMode::Wait} initial={false} onExitComplete={|| log("gone")}>
            <motion::Div key={step} data-k={format!("v{step}")} initial={target! { "opacity" => 0, "y" => 12 }}
                animate={target! { "opacity" => 1, "y" => 0 }} exit={target! { "opacity" => 0, "y" => -12 }}
                transition={Transition::tween(0.15)}>{step}</motion::Div>
        </AnimatePresence>
    }
}

fn slides() -> Variants {
    Variants::new([(
        "center",
        target! { "opacity" => 1, "x" => 0 }.with_transition(Transition::spring(520.0, 42.0).mass(0.7)),
    )])
    .with("enter", |direction| target! { "opacity" => 0, "x" => 24.0 * direction })
    .with("exit", |direction| {
        target! { "opacity" => 0, "x" => -24.0 * direction }.with_transition(Transition::tween(0.08).ease(Ease::EaseIn))
    })
}
#[component]
fn Carousel() -> Node {
    let step = use_step();
    let direction = if step % 2 == 1 { 1.0 } else { -1.0 };
    let variants = use_memo((), slides);
    jsx! {
        <AnimatePresence mode={PresenceMode::Wait} initial={false} custom={direction}>
            <motion::Div key={step} data-k={format!("v{step}")} custom={direction} variants={variants}
                initial="enter" animate="center" exit="exit">{step}</motion::Div>
        </AnimatePresence>
    }
}

#[component]
fn Gestures() -> Node {
    let style = boxed().merge(style! { "position" => "absolute", "left" => px(300), "top" => px(100) });
    jsx! {
        <motion::Button data-k="a" style={style} whileHover={target! { "scale" => 1.3, "opacity" => 0.5 }}
            whileTap={target! { "y" => 8, "scale" => 0.9 }} transition={Transition::tween(0.15)} />
    }
}

#[component]
fn Place() -> Node {
    let to = if use_step() == 1 {
        target! { "y" => "-50%", "x" => "50%", "width" => "50%" }
    } else {
        target! { "y" => 0, "x" => 10, "width" => 60 }
    };
    jsx! { <motion::Div data-k="a" style={boxed()} initial={target! { "y" => "100%" }} animate={to} transition={Transition::tween(0.2)} /> }
}

#[component]
fn Values() -> Node {
    let step = use_step();
    let x = use_motion_value(0);
    let half = use_transform(&x, |x| x / 2.0);
    let seen = use_memo(x.clone(), || x.map_range([0.0, 200.0], [1.0, 0.0]));
    use_effect(step, with!((x) move || {
        let moving = (step != 0).then(|| {
            animate(&x, if step == 1 { 200 } else { 0 }, Transition::spring(300.0, 20.0)).on_complete(|| log("done"))
        });
        move || if let Some(moving) = moving { moving.stop() }
    }));
    let scale = if step == 1 { 1.02 } else { 1.0 };
    jsx! {
        <>
            <motion::Div data-k="a" style={MotionStyle::from(boxed()).with("x", &x).with("opacity", &seen)} />
            <motion::Div data-k="b" style={MotionStyle::from(boxed()).with("x", &half).with("scale", scale)} />
        </>
    }
}

#[component]
fn List() -> Node {
    let keys = if use_step() == 1 { ["b", "d", "c"] } else { ["a", "b", "c"] };
    let small = |scale: f64| target! { "opacity" => 0, "scale" => scale };
    jsx! {
        <AnimatePresence>
            {keys.iter().map(|key| jsx! {
                <motion::Div key={*key} data-k={*key} initial={small(0.5)} animate={target! { "opacity" => 1, "scale" => 1 }}
                    exit={small(0.0)} transition={Transition::tween(if *key == "a" { 0.3 } else { 0.1 })}>{*key}</motion::Div>
            }).collect::<Vec<_>>()}
        </AnimatePresence>
    }
}

ui_base::anime_element! { Badge "flx-ui-mention-badge-surface" Folder "flx-app-guild-folder-guilds" Plain "flx-plain" }

#[component]
fn AnimeBadge() -> Node {
    let step = use_step();
    jsx! {
        <motion::AnimePresence enterOnMount={false}>
            {(step != 1).then(|| jsx! {
                <Badge data-k="a" className="mine" from={target! { "opacity" => 0, "scale" => 0 }} to={target! { "opacity" => 1, "scale" => 1 }}
                    leave={false} tween={Transition::spring(500.0, 22.0)}>{step}</Badge>
            })}
        </motion::AnimePresence>
    }
}

#[component]
fn AnimeFolder() -> Node {
    let step = use_step();
    let shut = target! { "opacity" => 0, "translateY" => "-0.5rem", "height" => 0 };
    jsx! {
        <motion::AnimePresence>
            {(step != 1).then(|| jsx! {
                <Folder key="a" data-k="a" from={&shut} to={target! { "opacity" => 1, "translateY" => "0rem", "height" => "auto" }}
                    leave={&shut} tween={Transition::tween(0.2).ease([0.25, 0.1, 0.25, 1.0])}><div style={style! { "height" => px(70) }} /></Folder>
            })}
            <motion::AnimeSpan key="b" data-k="b">"b"</motion::AnimeSpan>
        </motion::AnimePresence>
    }
}

#[component]
fn AnimeBar() -> Node {
    let on = use_step() == 1;
    let tween = Transition::tween(0.2).ease(Ease::EaseOut);
    jsx! {
        <>
            <motion::AnimeSpan data-k="a" style={style! { "display" => "block", "width" => px(4) }} from={false} tween={tween}
                to={target! { "opacity" => 1, "height" => if on { "2.5rem" } else { "0.5rem" } }} />
            <Plain data-k="b" style={boxed().with("display", "block")} from={target! { "borderRadius" => "10px" }}
                to={target! { "borderRadius" => if on { "30%" } else { "50%" }, "rotate" => if on { 90 } else { 0 } }}
                tween={Transition::tween(0.15).delay(0.05).of("rotate", Transition::tween(0.3).ease(Ease::Linear))} />
            <Plain data-k="c" style={boxed().with("display", "block")} from={false} to={target! { "translateX" => if on { 40 } else { 0 } }} />
        </>
    }
}

#[component]
fn AnimePill() -> Node {
    let style = boxed().merge(style! { "display" => "block", "position" => "absolute", "left" => px(300), "top" => px(100) });
    let low = target! { "opacity" => 0, "translateY" => 12, "scale" => 0.96 };
    jsx! {
        <motion::AnimePresence>
            {(use_step() != 1).then(|| jsx! {
                <motion::AnimeButton key="a" data-k="a" style={style} from={&low} to={target! { "opacity" => 1, "translateY" => 0, "scale" => 1 }}
                    leave={low.clone().with_transition(Transition::tween(0.16).ease(Ease::InOut(2.0)))}
                    tween={Transition::tween(0.18).ease(Ease::Out(3.0))} hover={target! { "scale" => 1.3 }} press={target! { "translateY" => 8 }} />
            })}
        </motion::AnimePresence>
    }
}

/// As `AuthSurfaceTransition` and `DiscoveryTransition`.
#[component]
fn AnimeSurface() -> Node {
    let step = use_step();
    let (first, second) = (use_ref(|| None::<HtmlElement>), use_ref(|| None::<HtmlElement>));
    use_layout_effect(step, move || {
        let (first, second) = (first.get()?, second.get()?);
        if step == 0 {
            let _ = first.style().set_property("opacity", "1");
            let _ = first.style().set_property("transform", "translateY(0px) scale(1)");
            return None;
        }
        let way = Transition::tween(0.24).ease(Ease::Out(4.0));
        let one = motion::anime(&first, &target! { "opacity" => [0, 1], "translateY" => [14, 0], "scale" => [0.985, 1.0] }, &way);
        let two = motion::anime(&second, &target! { "opacity" => [0, 1], "translateY" => [8, 0] }, &Transition::tween(0.18));
        let two = two.on_complete(|| log("done"));
        Some(move || [one, two].iter().for_each(motion::Anime::revert))
    });
    jsx! { <><div ref={first} data-k="a" style={boxed()} /><div ref={second} data-k="b">"b"</div></> }
}

/// As the mark behind `SegmentedTabs`; `around`: in something that is growing itself.
#[component]
fn Tabs(around: bool) -> Node {
    let step = use_step();
    let mark = jsx! {
        <div style={style! { "position" => "relative", "width" => px(306), "height" => px(40) }}>
            <motion::Div data-k="a" layout transition={Transition::spring(500.0, 35.0)} style={style! {
                "position" => "absolute", "top" => px(3), "height" => px(30), "background" => "#334",
                "width" => format!("calc((100% - 6px) / {})", if step == 3 { 2 } else { 3 }),
                "inset-inline-start" => format!("calc(3px + (100% - 6px) * {} / 3)", step % 3),
            }} />
        </div>
    };
    if !around {
        return mark;
    }
    jsx! {
        <motion::Div data-k="o" initial={target! { "scale" => 0.5 }} animate={target! { "scale" => 1 }} style={style! { "width" => px(400) }}
            transition={Transition::tween(0.6).ease(Ease::Linear)}>{mark}</motion::Div>
    }
}

/// As the tiles of `AccountSwitcherGrid`.
#[component]
fn Tiles() -> Node {
    let keys = if use_step() == 1 { ["c", "a", "b"] } else { ["a", "b", "c"] };
    let wide = |key: &str| if key == keys[0] { 90 } else { 60 };
    jsx! {
        <div style={style! { "display" => "flex" }}>
            {keys.iter().map(|key| jsx! {
                <motion::Li key={*key} data-k={*key} layout={motion::Layout::Position} transition={Transition::tween(0.18).ease(Ease::EaseOut)}
                    style={style! { "width" => px(wide(key)), "height" => px(30), "flex" => "none", "display" => "block" }}>{*key}</motion::Li>
            }).collect::<Vec<_>>()}
        </div>
    }
}

/// As `CallParticipantsRow`.
#[component]
fn Row() -> Node {
    let keys = match use_step() { 1 => vec!["a", "b", "c"], 2 => vec!["b", "c"], _ => vec!["a", "b"] };
    jsx! {
        <div style={style! { "display" => "flex", "justify-content" => "center", "gap" => px(10) }}>
            <AnimatePresence initial={false}>
                {keys.iter().map(|key| jsx! {
                    <motion::Button key={*key} data-k={*key} layout style={boxed()} initial={target! { "opacity" => 0, "scale" => 0.75 }}
                        animate={target! { "opacity" => 1, "scale" => 1 }} exit={target! { "opacity" => 0, "scale" => 0.1 }}
                        transition={Transition::spring(500.0, 30.0)}>{*key}</motion::Button>
                }).collect::<Vec<_>>()}
            </AnimatePresence>
        </div>
    }
}

#[component]
fn Grows() -> Node {
    let on = use_step() == 1;
    jsx! { <motion::Div data-k="a" layout style={style! { "width" => px(if on { 200 } else { 60 }), "height" => px(40), "margin-left" => px(if on { 50 } else { 0 }) }} /> }
}

pub fn page(name: &str) -> Option<Node> {
    Some(match name {
        "tween" => jsx! { <Tween /> },
        "spring" => jsx! { <Springs /> },
        "chosen" => jsx! { <Chosen /> },
        "of" => jsx! { <OfOne /> },
        "frames" => jsx! { <Frames /> },
        "height" => jsx! { <Height /> },
        "presence" => jsx! { <Presence /> },
        "wait" => jsx! { <Wait /> },
        "carousel" => jsx! { <Carousel /> },
        "gestures" => jsx! { <Gestures /> },
        "place" => jsx! { <Place /> },
        "values" => jsx! { <Values /> },
        "list" => jsx! { <List /> },
        "tabs" => jsx! { <Tabs around={false} /> },
        "tabs around" => jsx! { <Tabs around /> },
        "tiles" => jsx! { <Tiles /> },
        "row" => jsx! { <Row /> },
        "grows" => jsx! { <Grows /> },
        "badge" => jsx! { <AnimeBadge /> },
        "folder" => jsx! { <AnimeFolder /> },
        "bar" => jsx! { <AnimeBar /> },
        "pill" => jsx! { <AnimePill /> },
        "surface" => jsx! { <AnimeSurface /> },
        _ => return None,
    })
}

/// `[stiffness, damping, mass, duration, bounce, velocity]`, a missing one `NaN`; the last answer is the whole duration.
#[wasm_bindgen]
pub fn moved(spring: bool, numbers: &[f64], ease: &[f64], from: &str, to: &str, times: &[f64]) -> Vec<String> {
    let value = |text: &str| text.parse::<f64>().map_or_else(|_| Val::from(text.to_owned()), Val::Num);
    let mut how = if spring { Transition::new().any_spring() } else { Transition::new() };
    let set: [fn(Transition, f64) -> Transition; 6] = [
        Transition::stiffness, Transition::damping, Transition::mass, Transition::duration, Transition::bounce, Transition::velocity,
    ];
    for (set, number) in set.iter().zip(numbers).filter(|(_, number)| !number.is_nan()) {
        how = set(how, *number);
    }
    let named = [Ease::EaseIn, Ease::EaseOut, Ease::EaseInOut, Ease::CircIn, Ease::CircOut, Ease::BackIn, Ease::BackOut, Ease::BackInOut, Ease::Anticipate];
    match ease {
        [a, b, c, d] => how = how.ease([*a, *b, *c, *d]),
        [one] => how = how.ease(named.get(*one as usize).copied().unwrap_or(Ease::Linear)),
        _ => {}
    }
    let written = |value: Val| match value {
        Val::Num(number) => number.to_string(),
        Val::Text(text) => text.to_string(),
        Val::Frames(_) => String::new(),
    };
    motion::sample(value(from), value(to), &how, times).into_iter().map(written).collect()
}
