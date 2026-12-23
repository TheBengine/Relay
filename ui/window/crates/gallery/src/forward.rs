// SPDX-License-Identifier: AGPL-3.0-or-later

//! Where the messages of `gallery/texts/actions.json` can be forwarded to.

use crate::actions::{message_of, Page, KNOWN};
use crate::page::routed;
use crate::{log, Scene};
use base::Id;
use state::slots::{self, MessageForward};
use state::{channel_frecency, channels, guild_members, guilds, permission, slowmode};
use view::prelude::*;

pub const SCENES: &[Scene] = &[
    ("actions/forward", || forwards(&["own"])),
    ("actions/forward-previews", || forwards(&["album", "film", "mature", "again", "preview", "files"])),
    ("actions/forward-search", || forwards(&["own"])),
    ("actions/forward-slowmode", || {
        const SLOW: Id = Id(3000000000000000017);
        use_effect((), || || slowmode().clear_channel(SLOW));
        shown(&["own"], jsx! {
            <button type="button" id="wait" onClick={|| slowmode().update_slowmode_remaining(SLOW, 3_000_000.0)}>"wait"</button>
        })
    }),
    ("actions/forward-comment", || forwards(&["own"])),
    ("actions/forward-several", || forwards(&["own"])),
    ("actions/forward-one", || forwards(&["own"])),
];

/// More places to forward to; the first of them is where the person was most often.
fn ready() {
    KNOWN.with(|known| {
        let all: Vec<_> = known.guilds.iter().cloned().chain([known.places.guild.clone()]).collect();
        guilds().handle_gateway_ready(&all);
        let mut places: Vec<&base::wire::Channel> = all.iter().flat_map(|guild| guild.channels.value().into_iter().flatten()).collect();
        places.push(&known.group);
        places.extend(&known.places.private);
        channels().handle_gateway_ready(&places);
        guild_members().handle_gateway_ready(&all, false);
        permission().handle_gateway_ready();
        let frequent = &known.places.frequent;
        if frequent.first().is_some_and(|first| channel_frecency().score_for(*first) == 0.0) {
            let now = base::time::now();
            for (place, id) in frequent.iter().enumerate() {
                (place..20).for_each(|_| channel_frecency().record_use(*id, Some(now)));
            }
        }
    });
}

#[component]
fn Forwards(names: Vec<&'static str>) -> Node {
    use_memo((), ready);
    let button = |name: &'static str| {
        let (message, channel) = message_of(name);
        let open = move || {
            slots::FORWARD_MESSAGE.call(MessageForward {
                message: message.clone(),
                source_channel: Some(channel.clone()),
                attachment_ids: Vec::new(),
                embed_indices: Vec::new(),
                on_success: Some(Callback::new(|goes_there: bool| log(format!("forwarded {goes_there}")))),
            });
        };
        jsx! { <button type="button" key={name} id={format!("forward-{name}")} onClick={open}>{name}</button> }
    };
    names.into_iter().map(button).collect::<Vec<_>>().into_node()
}

fn forwards(names: &[&'static str]) -> Node {
    shown(names, Node::Empty)
}
fn shown(names: &[&'static str], more: Node) -> Node {
    routed(jsx! { <Page><Forwards names={names.to_vec()} />{more}</Page> })
}
