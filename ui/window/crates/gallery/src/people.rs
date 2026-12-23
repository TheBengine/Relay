// SPDX-License-Identifier: AGPL-3.0-or-later

//! People and communities the stores know; the rest of `avatars/` is in `avatars.rs`.

use crate::avatars::row;
use crate::{log, Scene};
use base::{wire, Id};
use serde_json::{json, Value};
use shared::avatars::*;
use shared::mention_badge::{MentionBadge, MentionBadgeAnimated};
use state::app::runtime_config_snapshot::RuntimeConfigSnapshot;
use state::{slots, User};
use std::rc::Rc;
use ui::components::SVGMasks;
use ui::popover::Popout;
use view::prelude::*;

pub const SCENES: &[Scene] = &[
    ("avatars/people", || later(in_all)),
    ("avatars/status-aware", || later(status_aware)),
    ("avatars/voice", || later(voice)),
    ("avatars/mock", || later(mock)),
    ("avatars/stack", || later(stack)),
    ("avatars/guild-icon", guild_icon),
    ("avatars/mentions", mentions),
];

const GUILD: Id = Id(5000000000000000002);
const GIVEN: &str = "/media/avatars/x/given.webp";
const GIVEN_MOVING: &str = "/media/avatars/x/a_given.webp";

fn wired() -> Vec<Value> {
    let person = |n: u64, username: &str, more: Value| {
        let mut person = json!({"id": (1000000000000000100 + n).to_string(), "username": username, "discriminator": "0001", "global_name": null, "avatar": null, "flags": 0});
        if let (Value::Object(person), Value::Object(more)) = (&mut person, more) {
            person.extend(more);
        }
        person
    };
    vec![
        person(0, "plain", json!({})),
        person(1, "still", json!({"avatar": "still", "global_name": "Still One"})),
        person(2, "moving", json!({"avatar": "a_moving"})),
        person(3, "lost", json!({"avatar": "lost"})),
        person(4, "machine", json!({"bot": true})),
        person(5, "system", json!({"system": true})),
        person(6, "member", json!({"avatar": "own"})),
        person(7, "unset", json!({"avatar": "own"})),
    ]
}
fn read<T: serde::de::DeserializeOwned>(value: Value) -> T {
    serde_json::from_value(value).expect("what the gallery wrote")
}

/// Tells the stores what the original's are made to answer.
fn use_people() -> Vec<Rc<User>> {
    use_memo((), || {
        let origin = dom::window().location().origin().unwrap_or_default();
        let told = state::runtime_config().apply_snapshot(RuntimeConfigSnapshot {
            api_code_version: 1,
            api_endpoint: format!("{origin}/api").into(),
            media_endpoint: format!("{origin}/media").into(),
            ..RuntimeConfigSnapshot::default()
        });
        told.expect("the gallery's own server");
        let all = wired();
        for (at, more) in [(6, json!({"nick": "Nick", "avatar": "a_here"})), (7, json!({"profile_flags": 1}))] {
            let mut member = json!({"user": all[at], "roles": [], "joined_at": "2026-01-01T00:00:00.000Z", "mute": false, "deaf": false});
            if let (Value::Object(member), Value::Object(more)) = (&mut member, more) {
                member.extend(more);
            }
            state::guild_members().handle_member_add(GUILD, &read::<wire::Member>(member));
        }
        for (at, status) in [(1, "online"), (2, "dnd"), (3, "idle"), (6, "online"), (5, "online")] {
            let news = json!({"user": {"id": all[at]["id"]}, "status": status, "mobile": at == 1});
            state::presence().handle_presence_update(&read::<wire::Presence>(news));
        }
        slots::USER_POPOUT.fill(|asked| {
            jsx! { <Popout position={ui::floating::Placement::RIGHT_START} tooltip={asked.tooltip.map(view::LazyText::Text)} render={|_: ui::popover::PopoutRender| Node::Empty}>{asked.child}</Popout> }
        });
        all.into_iter().map(|user| Rc::new(User::new(&read::<wire::User>(user)))).collect()
    })
}
fn each(people: &[Rc<User>], draw: impl Fn(&Rc<User>) -> Node) -> Node {
    row(people.iter().map(draw).collect())
}
fn toggle(id: &'static str, on: State<bool>) -> Node {
    jsx! { <button type="button" id={id} onClick={move || on.toggle()}>{id}</button> }
}

#[component]
fn Shown(draw: fn() -> Node) -> Node {
    draw()
}
/// Shown on a click, as pictures come in their own time.
fn later(draw: fn() -> Node) -> Node {
    let on = use_state(|| false);
    if on.get() {
        return jsx! { <Shown draw={draw} /> };
    }
    jsx! { <button type="button" id="show" onClick={move || on.set(true)}>"show"</button> }
}

fn in_all() -> Node {
    let people = use_people();
    let (force, ignoring) = (use_state(|| false), use_state(|| false));
    let [plain, still, moving, ..] = &people[..] else { return Node::Empty };
    jsx! { <>
        <SVGMasks />
        {each(&people, |p| jsx! { <Avatar key={p.id} user={p} size={40.0} /> })}
        {each(&people, |p| jsx! {
            <Avatar key={p.id} user={p} size={48.0} guildId={GUILD} status="online" isClickable data-flx={format!("own-{}", p.username)} />
        })}
        {row(vec![
            jsx! { <Avatar user={plain} size={32.0} status="strange" isTyping isMobileStatus className="mine" mediaSize={512.0} /> },
            jsx! { <Avatar user={still} size={32.0} mediaSize={512.0} avatarUrl={state::user::avatar_utils::get_default_avatar_url(still.id)} /> },
            jsx! { <Avatar user={still} size={32.0} avatarUrl={GIVEN} hoverAvatarUrl={GIVEN_MOVING} status="dnd" disableStatusTooltip showOffline={false} /> },
            jsx! { <Avatar user={moving} size={32.0} hoverAvatarUrl="" /> },
            jsx! { <Avatar user={still} size={32.0} style={style! { "width" => px(60), "height" => px(20) }} /> },
        ])}
        {row(vec![jsx! { <Avatar user={moving} size={80.0} forceAnimate={force.get()} forceAnimateIgnoringSettings={ignoring.get()} status="idle" animateStatusCutout data-flx="moves" /> }])}
        {toggle("force", force)}{toggle("ignoring", ignoring)}
    </> }
}

fn status_aware() -> Node {
    let people = use_people();
    let [plain, still, moving, ..] = &people[..] else { return Node::Empty };
    jsx! { <>
        <SVGMasks />
        <StatusAwareAvatar user={None::<Rc<User>>} size={40.0} />
        {each(&people, |p| jsx! { <StatusAwareAvatar key={p.id} user={p.clone()} size={40.0} /> })}
        {each(&people, |p| jsx! { <StatusAwareAvatar key={p.id} user={p.clone()} size={40.0} guildId={GUILD} showOffline={false} isClickable className="mine" animateStatusCutout /> })}
        {row(vec![
            jsx! { <StatusAwareAvatar user={still.clone()} size={40.0} disablePresence /> },
            jsx! { <StatusAwareAvatar user={still.clone()} size={40.0} status="dnd" /> },
            jsx! { <StatusAwareAvatar user={still.clone()} size={40.0} isMobile={false} disableStatusTooltip /> },
            jsx! { <StatusAwareAvatar user={plain.clone()} size={40.0} status="online" isMobile={true} isTyping /> },
            jsx! { <StatusAwareAvatar user={moving.clone()} size={40.0} forceAnimate mediaSize={256.0} avatarUrl={GIVEN} hoverAvatarUrl="" /> },
            jsx! { <StatusAwareAvatar user={moving.clone()} size={40.0} forceAnimateIgnoringSettings /> },
        ])}
    </> }
}

fn voice() -> Node {
    let people = use_people();
    let speaking = use_state(|| false);
    let speaks = speaking.get();
    let [_, still, moving, _, _, _, member, _] = &people[..] else { return Node::Empty };
    jsx! { <>
        <SVGMasks />
        {each(&people, |p| jsx! { <AvatarWithPresence key={p.id} user={p} size={32.0} /> })}
        {each(&people, |p| jsx! { <AvatarWithPresence key={p.id} user={p} size={48.0} guildId={GUILD} muted className="mine" ariaLabel="Someone" /> })}
        {row(vec![
            jsx! { <AvatarWithPresence user={moving} size={48.0} speaking={speaks} deafened /> },
            jsx! { <AvatarWithPresence user={still} size={24.0} speaking={speaks} muted deafened /> },
            jsx! { <AvatarWithPresence user={member} size={80.0} speaking={speaks} guildId={GUILD} /> },
        ])}
        {toggle("speak", speaking)}
    </> }
}

fn mock() -> Node {
    use_people();
    row(vec![
        jsx! { <SVGMasks /> },
        jsx! { <MockAvatar size={12.0} /> },
        jsx! { <MockAvatar size={40.0} status="online" className="mine" data-flx="own" /> },
        jsx! { <MockAvatar size={40.0} status="offline" showOffline={false} isClickable /> },
        jsx! { <MockAvatar size={40.0} status="idle" isTyping userTag="User 1" isClickable id="x" /> },
        jsx! { <MockAvatar size={80.0} status="online" isMobileStatus disableStatusTooltip avatarUrl={GIVEN} hoverAvatarUrl={GIVEN_MOVING} shouldPlayAnimated /> },
    ])
}

fn stack() -> Node {
    let people = use_people();
    let [plain, still, moving, ..] = &people[..] else { return Node::Empty };
    let few = |list: &[&Rc<User>]| list.iter().map(|user| Rc::clone(user)).collect::<Vec<_>>();
    let mocks = |count: u32, size: f64, named: bool| {
        let one = |i: u32| jsx! { <MockAvatar key={i} size={size} userTag={if named { format!("User {i}") } else { "Mock User".into() }} /> };
        (1..=count).map(one).collect::<Vec<_>>()
    };
    jsx! { <>
        <SVGMasks />
        {row(vec![
            jsx! { <AvatarStack users={people.clone()} /> },
            jsx! { <AvatarStack users={people.clone()} guildId={GUILD} size={40.0} maxVisible={8} /> },
            jsx! { <AvatarStack users={few(&[still, still, moving])} showTooltips={false} className="mine" overlap={-4.0} /> },
        ])}
        {row(vec![
            jsx! { <AvatarStack users={people.clone()} enableProfileModal={false} maxVisible={2} remainingContent={jsx! { <b>"more"</b> }} /> },
            jsx! { <AvatarStack users={few(&[plain, still])} enableProfileModal={false} showTooltips={false} /> },
            jsx! {
                <AvatarStack users={people.clone()} maxVisible={6} size={16.0}
                    renderAvatar={|(user, size, index): StackedAvatar| if index == 1 { Node::Empty } else { jsx! { <i>{user.username.clone()}" "{size}</i> } }}
                    onUserContextMenu={|(e, user, index): (MouseEvent, Rc<User>, usize)| { e.prevent_default(); log(format!("menu {} {index}", user.username)); }} />
            },
            jsx! { <AvatarStack users={Vec::new()} /> },
            jsx! { <AvatarStack /> },
        ])}
        {row(vec![
            jsx! { <AvatarStack size={32.0} maxVisible={3}>{mocks(5, 32.0, true)}</AvatarStack> },
            jsx! { <AvatarStack size={12.0} maxVisible={5}>{mocks(2, 12.0, false)}<b>"x"</b>{Node::Empty}</AvatarStack> },
        ])}
    </> }
}

fn guild_icon() -> Node {
    use_people();
    let icon = use_state(|| Some(Str::from("still")));
    const NAMES: [&str; 8] = ["The Commons", "WWW WWW WWW", "a-b c_d", "Æblegrød", "👨‍👩‍👧 family", "日本 語", "one two three four five six seven", "   "];
    jsx! { <>
        {row(vec![
            jsx! { <GuildIcon id={Id(7)} name="Home of all" icon={icon.get()} /> },
            jsx! { <GuildIcon id={Id(7)} name="Tom's Diner & Co" sizePx={48.0} className="mine" /> },
            jsx! { <GuildIcon id={Id(7)} name="" sizePx={32.0} data-flx="own" aria-hidden={true} data-jump-link-guild-icon="" /> },
            jsx! { <GuildIcon id={Id(7)} name="Moves" icon="a_moving" sizePx={64.0} data-flx="moves" /> },
            jsx! { <GuildIcon id={Id(7)} name="Lost" icon="lost" sizePx={64.0} /> },
        ])}
        {row(NAMES.map(|name| jsx! { <GuildIcon key={name} id={Id(7)} name={name} sizePx={48.0} /> }).to_vec())}
        <GuildAcronym name="Bare" className="mine" /><GuildAcronym name="Bare too" data-flx="own" />
        {["still", "other", "a_moving", "lost"].map(|to| jsx! { <button type="button" id={to} key={to} onClick={move || icon.set(Some(to.into()))}>{to}</button> }).to_vec()}
        <button type="button" id="none" onClick={move || icon.set(None)}>"none"</button>
    </> }
}

fn mentions() -> Node {
    let count = use_state(|| 0u32);
    let n = count.get();
    jsx! { <>
        {row([0, 1, 9, 10, 99, 100, 999, 1000, 1500, 25000, 1234567].map(|n: u32| jsx! { <span key={n}><MentionBadge mentionCount={n} />" "<MentionBadge mentionCount={n} size="small" /></span> }).to_vec())}
        {row(vec![
            jsx! { <MentionBadgeAnimated mentionCount={n} /> },
            jsx! { <MentionBadgeAnimated mentionCount={n} size="small" /> },
            jsx! { <MentionBadgeAnimated mentionCount={5} /> },
            jsx! { <MentionBadgeAnimated mentionCount={5u32.saturating_sub(n)} /> },
        ])}
        {[0u32, 1, 5, 200].map(|to| jsx! { <button type="button" id={format!("n{to}")} key={to} onClick={move || count.set(to)}>{to}</button> }).to_vec()}
    </> }
}
