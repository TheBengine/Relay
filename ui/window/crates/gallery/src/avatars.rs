// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::{log, Scene};
use icons::CrownIcon;
use ui::components::{BaseAvatar, StatusAppearance, StatusIndicator, SVGMasks};
use view::prelude::*;

pub const SCENES: &[Scene] = &[
    ("avatars/masks", || jsx! { <SVGMasks /> }),
    ("avatars/status-indicator", status_indicator),
    ("avatars/sizes", sizes),
    ("avatars/sizes-typing", sizes_typing),
    ("avatars/statuses", statuses),
    ("avatars/labels", labels),
    ("avatars/badges", badges),
    ("avatars/cutout-moves", cutout_moves),
    ("avatars/loading", loading),
    ("avatars/hover-picture", hover_picture),
];

pub const SIZES: [f64; 11] = [16.0, 20.0, 24.0, 32.0, 36.0, 40.0, 44.0, 48.0, 56.0, 80.0, 120.0];
const ODD: [f64; 6] = [12.0, 18.0, 28.0, 64.0, 100.0, 140.0];
const STATUSES: [&str; 6] = ["online", "idle", "dnd", "offline", "invisible", "strange"];
const BROKEN: &str = "data:image/png;base64,AAAA";

fn picture(a: &str, b: &str) -> Str {
    let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><path fill="{a}" d="M0 0h64v64H0z"/><circle cx="24" cy="24" r="20" fill="{b}"/></svg>"#);
    format!("data:image/svg+xml,{}", String::from(view::js_sys::encode_uri_component(&svg))).into()
}
pub fn ann() -> Str {
    picture("teal", "gold")
}
pub fn bob() -> Str {
    picture("crimson", "white")
}

pub fn row(children: Vec<Node>) -> Node {
    let style = style! { "display" => "flex", "gap" => px(8), "align-items" => "center", "margin-bottom" => px(6) };
    jsx! { <div style={style}>{children}</div> }
}

fn status_indicator() -> Node {
    jsx! { <>
        <SVGMasks />
        {STATUSES.map(|s| jsx! { <StatusIndicator key={s} status={s} /> }).to_vec()}
        <StatusIndicator status="idle" size={40.0} className="mine" />
        <StatusIndicator status="dnd" size={24.0} appearance={StatusAppearance::Monochrome} />
        <StatusIndicator status="online" size={24.0} appearance={StatusAppearance::Monochrome} monochromeColor="orange" />
    </> }
}

fn in_sizes(rows: [fn(f64) -> Node; 2]) -> Node {
    let all = [&SIZES[..], &ODD[..]].map(|sizes| {
        let [a, b] = rows.map(|draw| row(sizes.iter().map(|size| draw(*size)).collect()));
        jsx! { <div>{a}{b}</div> }
    });
    jsx! { <><SVGMasks />{all.to_vec()}</> }
}
fn sizes() -> Node {
    in_sizes([
        |s| jsx! { <BaseAvatar size={s} avatarUrl={ann()} /> },
        |s| jsx! { <BaseAvatar size={s} avatarUrl={ann()} status="online" /> },
    ])
}
fn sizes_typing() -> Node {
    in_sizes([
        |s| jsx! { <BaseAvatar size={s} avatarUrl={ann()} status="online" isTyping /> },
        |s| jsx! { <BaseAvatar size={s} avatarUrl={ann()} status="online" isMobileStatus /> },
    ])
}

fn statuses() -> Node {
    let rows = (0..7).map(|i| {
        let one = |size: f64, status: Option<&'static str>| {
            jsx! {
                <BaseAvatar size={size} avatarUrl={ann()} status={status.map(Str::from)} showOffline={i != 1} isMobileStatus={i == 2}
                    animateStatusCutout={i == 3 || i == 5} isTyping={i == 4 || i == 5} disableStatusTooltip={i == 6} />
            }
        };
        let mut all: Vec<Node> = STATUSES.iter().map(|s| one(48.0, Some(s))).collect();
        all.extend([one(48.0, None), one(50.0, Some("idle"))]);
        row(all)
    });
    jsx! { <><SVGMasks />{rows.collect::<Vec<_>>()}</> }
}

fn labels() -> Node {
    jsx! { <>
        <SVGMasks />
        <BaseAvatar size={40.0} avatarUrl={ann()} isClickable />
        <BaseAvatar size={40.0} avatarUrl={ann()} isClickable userTag="ann#0001" />
        <BaseAvatar size={40.0} avatarUrl={ann()} isClickable userTag="ann#0001" status="dnd" statusLabel="Busy" className="mine too" data-flx="own" data-flx-user-id="7" />
        <BaseAvatar size={40.0} avatarUrl={ann()} userTag="ann" statusLabel="" status="idle" />
        <BaseAvatar size={40.0} avatarUrl={ann()} isTyping />
        <BaseAvatar size={40.0} avatarUrl="" status="online" showSkeleton />
    </> }
}

fn badges() -> Node {
    let rows = [16.0, 32.0, 40.0, 80.0, 90.0].map(|s| {
        row(vec![
            jsx! { <BaseAvatar size={s} avatarUrl={ann()} customStatusBadge={jsx!(<CrownIcon weight="fill" />)} customStatusBadgeColor="gold" customStatusBadgeLabel="Owner" /> },
            jsx! { <BaseAvatar size={s} avatarUrl={ann()} status="idle" customStatusBadge={jsx!(<CrownIcon />)} /> },
            jsx! { <BaseAvatar size={s} avatarUrl={ann()} status="online" isMobileStatus customStatusBadge="x" customStatusBadgeScale={2.0} customStatusBadgeMaskId="flx-mask-presence-dnd" /> },
            jsx! { <BaseAvatar size={s} avatarUrl={ann()} customStatusBadge="x" customStatusBadgeScale={0.2} customStatusBadgeMaxSizeRatio={0.3} customStatusBadgeCutoutPaddingScale={3.0} animateStatusCutout /> },
            jsx! { <BaseAvatar size={s} avatarUrl={ann()} customStatusBadge="x" customStatusBadgeScale={f64::NAN} customStatusBadgeCutoutPaddingScale={f64::INFINITY} customStatusBadgeMaxSizeRatio={-1.0} /> },
            jsx! { <BaseAvatar size={s} avatarUrl={ann()} customStatusBadge="x" isTyping /> },
        ])
    });
    jsx! { <><SVGMasks />{rows.to_vec()}</> }
}

fn cutout_moves() -> Node {
    let status = use_state(|| Some(Str::from("online")));
    let (typing, mobile) = (use_state(|| false), use_state(|| false));
    jsx! { <>
        <SVGMasks />
        {[32.0, 50.0, 80.0].map(|s| jsx! {
            <BaseAvatar key={s.to_string()} size={s} avatarUrl={ann()} status={status.get()} isTyping={typing.get()} isMobileStatus={mobile.get()} animateStatusCutout showOffline={false} />
        }).to_vec()}
        <button type="button" id="typing" onClick={move || typing.toggle()}>"typing"</button>
        <button type="button" id="mobile" onClick={move || mobile.toggle()}>"mobile"</button>
        <button type="button" id="idle" onClick={move || status.set(Some("idle".into()))}>"idle"</button>
        <button type="button" id="offline" onClick={move || status.set(Some("offline".into()))}>"offline"</button>
        <button type="button" id="none" onClick={move || status.set(None)}>"none"</button>
    </> }
}

fn loads() -> [(&'static str, Str); 7] {
    [
        ("ann", ann()), ("bob", bob()), ("broken", BROKEN.into()), ("none", "".into()), ("late", "/pictures/late.svg".into()),
        ("later", "/pictures/later.svg".into()), ("heals", "/pictures/heals.svg".into()),
    ]
}
fn name_of(url: &Str) -> &'static str {
    loads().iter().find(|(_, known)| known == url).map_or("undefined", |(name, _)| name)
}
fn loading() -> Node {
    let url = use_state(|| Str::EMPTY);
    let shown = use_state(|| true);
    jsx! { <>
        <SVGMasks />
        {loads().map(|(name, to)| jsx! { <button type="button" key={name} id={name} onClick={move || url.set(to.clone())}>{name}</button> }).to_vec()}
        <button type="button" id="toggle" onClick={move || shown.toggle()}>"toggle"</button>
        {shown.get().then(|| jsx! {
            <BaseAvatar size={80.0} avatarUrl={url.get()} status="online" showSkeleton onImageLoaded={|url: Str| log(format!("loaded {}", name_of(&url)))} />
        })}
        {shown.get().then(|| jsx! { <BaseAvatar size={40.0} avatarUrl={url.get()} /> })}
        {name_of(&url.get())}
    </> }
}

fn hover_picture() -> Node {
    let (play, force) = (use_state(|| false), use_state(|| false));
    jsx! { <>
        <SVGMasks />
        <BaseAvatar size={80.0} avatarUrl={ann()} hoverAvatarUrl={bob()} shouldPlayAnimated={play.get()} forceAnimatedPlayback={force.get()} showSkeleton isClickable userTag="x" />
        <BaseAvatar size={80.0} avatarUrl={ann()} hoverAvatarUrl="" shouldPlayAnimated />
        <button type="button" id="play" onClick={move || play.toggle()}>"play"</button>
        <button type="button" id="force" onClick={move || force.toggle()}>"force"</button>
    </> }
}
