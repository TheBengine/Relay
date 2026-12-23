// SPDX-License-Identifier: AGPL-3.0-or-later

//! Messages of `gallery/texts/messages.json` in the real stores.

use crate::markdown::with_popout;
use crate::{log, Scene};
use area_messages::row::{
    create_channel_stream, is_new_message_group, BlockedMessageGroups, ChannelMessage,
    ChannelStreamItem, ChannelStreamType, CollapsedVariant, MessageBehaviorOverrides, MessageGroup,
    MessagePreviewContext, MessagePreviewOverrides, StreamContent, StreamJump, StreamOptions,
};
use base::{wire, Id};
use serde::Deserialize;
use state::app::runtime_config_snapshot::{InstanceAppPublic, RuntimeConfigSnapshot};
use state::messaging::messaging_message::MessageOptions;
use state::slots::{self, PreviewPlace};
use state::{
    channels, guild_members, guilds, message_edit, message_references, relationships,
    runtime_config, user_settings, users, Channel, Message,
};
use std::cell::{Cell, OnceCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use ui::components::SVGMasks;
use view::prelude::*;
use wire::Field::{self, Is};

pub const SCENES: &[Scene] = &[
    ("messages/cosy", || rows("user", false)),
    ("messages/compact", || rows("user", true)),
    ("messages/system", || rows("system", false)),
    ("messages/group", || rows("group", false)),
    ("messages/unknown", || rows("unknown", false)),
    ("messages/unknown-compact", || rows("unknown", true)),
    ("messages/client-system", || rows("client", false)),
    ("messages/states", || rows("states", false)),
    ("messages/states-compact", || rows("states", true)),
    ("messages/hover", || rows("user", false)),
    ("messages/keyboard", || rows("user", false)),
    ("messages/system-compact", system_compact),
    ("messages/marked", marked),
    ("messages/editing", editing),
    ("messages/blocked", blocked),
    ("messages/grouping", grouping),
];

#[derive(Deserialize)]
struct Known {
    me: wire::User,
    users: Vec<wire::User>,
    guild: wire::GuildReady,
    group: wire::Channel,
    relationships: Vec<wire::Relationship>,
    messages: BTreeMap<String, Vec<wire::Message>>,
}

thread_local! {
    static KNOWN: Known = serde_json::from_str(include_str!("../../../gallery/texts/messages.json")).expect("messages of the gallery");
    static READY: OnceCell<()> = const { OnceCell::new() };
}

fn text(id: Option<Id>) -> Option<String> {
    id.map(|id| id.to_string())
}
fn yes(is: bool) -> Option<&'static str> {
    is.then_some("true")
}

/// What `gallery/original/stand_ins.tsx` draws for other areas.
fn fill_slots() {
    slots::EMOJI_POPOUT.fill(|asked| {
        jsx! { <ui::FocusRing offset={-2.0}>{with_popout(asked.child)}</ui::FocusRing> }
    });
    slots::USER_POPOUT.fill(|asked| with_popout(asked.child));
    slots::MESSAGE_ACTION_BAR.fill(|bar| {
        jsx! {
            <button type="button" data-part="action-bar" data-message={bar.message.id.to_string()} data-active={yes(bar.is_active)}
                onClick={move || bar.on_popout_toggle.call(true)}>"\u{2026}"</button>
        }
    });
    slots::MESSAGE_ATTACHMENTS.fill(|parts| {
        let preview = parts.preview.map(|place| match place {
            PreviewPlace::Settings => "SETTINGS",
            PreviewPlace::ListPopout => "LIST_POPOUT",
        });
        jsx! {
            <div data-part="attachments" data-count={parts.message.attachments.len()} data-hovering={yes(parts.is_hovering)}
                data-compact={yes(parts.message_display_compact)} data-preview={preview}
                data-suppress={yes(parts.suppress_message_actions)} />
        }
    });
    slots::AUTHOR_POPOUT.fill(|popout| {
        let toggle = popout.on_toggle;
        jsx! {
            <span data-part="popout" data-user={popout.user.id.to_string()} data-webhook={text(popout.webhook)}
                data-guild={text(popout.guild)} data-channel={text(popout.channel)}
                data-message={text(popout.message.map(|message| message.id))}
                onClick={move || if let Some(toggle) = &toggle { toggle.call(true) }} style={style! { "display" => "contents" }}>
                {popout.child}
            </span>
        }
    });
    slots::EDITING_MESSAGE_INPUT.fill(|input| {
        let (submit, cancel) = (input.on_submit, input.on_cancel);
        jsx! {
            <span data-part="editing" data-message={input.message.id.to_string()}>
                <button type="button" onClick={move || submit.call(" changed \n> ".into())}>"submit"</button>
                <button type="button" onClick={move || cancel.run()}>"cancel"</button>
            </span>
        }
    });
    slots::MESSAGE_REACTIONS
        .fill(|message| jsx!(<div data-part="reactions" data-message={message.id.to_string()} />));
    slots::MESSAGE_POLL
        .fill(|message| jsx!(<div data-part="poll" data-message={message.id.to_string()} />));
}

/// The stores as after signing in.
fn use_stores() {
    use_memo((), || {
        markdown::start();
        fill_slots();
        READY.with(|ready| *ready.get_or_init(|| KNOWN.with(sign_in)));
    });
}

fn sign_in(known: &Known) {
    let at = dom::window().location().origin().unwrap_or_default();
    let mut app_public = InstanceAppPublic::default();
    app_public.branding.product_name = "Relay".into();
    let snapshot = RuntimeConfigSnapshot {
        api_code_version: 1,
        static_cdn_endpoint: format!("{at}/static").into(),
        media_endpoint: format!("{at}/media").into(),
        web_app_endpoint: at.clone().into(),
        api_endpoint: format!("{at}/api").into(),
        app_public: Rc::new(app_public),
        ..Default::default()
    };
    if let Err(error) = runtime_config().apply_snapshot(snapshot) {
        log(format!("no configuration: {error}"));
    }
    let session = host::session::session();
    session.pretend(known.me.id, "token");
    users().handle_gateway_ready(
        &session
            .current_account()
            .map(|account| account.key.clone())
            .unwrap_or_default(),
        &known.me,
        false,
    );
    users().cache_users(&known.users);
    let guild = std::slice::from_ref(&known.guild);
    guilds().handle_gateway_ready(guild);
    let mut all: Vec<&wire::Channel> = known.guild.channels.value().into_iter().flatten().collect();
    all.push(&known.group);
    channels().handle_gateway_ready(&all);
    guild_members().handle_gateway_ready(guild, false);
    relationships().load_relationships(&known.relationships);
    let messages: Vec<wire::Message> = known.messages.values().flatten().cloned().collect();
    message_references().handle_messages_fetch_success(&messages);
}

fn messages(name: &str) -> Vec<Rc<Message>> {
    KNOWN.with(|known| {
        known
            .messages
            .get(name)
            .into_iter()
            .flatten()
            .map(|message| Rc::new(Message::new(message)))
            .collect()
    })
}
fn channel_of(message: &Message) -> Rc<Channel> {
    channels()
        .get_channel(message.channel_id)
        .expect("a channel of the gallery")
}

fn groups(name: &str, compact: bool) -> Vec<Node> {
    let mut groups: Vec<Vec<Rc<Message>>> = Vec::new();
    for message in messages(name) {
        match groups.last_mut() {
            Some(group) if !is_new_message_group(group.last().map(|last| &**last), &message) => {
                group.push(message)
            }
            _ => groups.push(vec![message]),
        }
    }
    let draw = |group: Vec<Rc<Message>>| {
        let (key, channel) = (group[0].id.to_string(), channel_of(&group[0]));
        jsx!(<MessageGroup key={key} messages={group} channel={channel} messageDisplayCompact={compact} />)
    };
    groups.into_iter().map(draw).collect()
}

fn rows(name: &str, compact: bool) -> Node {
    use_stores();
    jsx! { <><SVGMasks />{groups(name, compact)}</> }
}

fn system_compact() -> Node {
    use_stores();
    let set = |compact: bool| {
        let settings = wire::UserSettings {
            message_display_compact: Is(compact),
            ..Default::default()
        };
        user_settings().update_user_settings(&settings, true);
    };
    use_memo((), move || set(true));
    use_effect((), move || move || set(false));
    jsx! { <><SVGMasks />{groups("system", true)}<SVGMasks />{groups("group", true)}</> }
}

fn marked() -> Node {
    use_stores();
    let list = messages("user");
    let (first, second, mine) = (list[0].clone(), list[1].clone(), list[4].clone());
    let channel = channel_of(&first);
    let overrides = MessagePreviewOverrides {
        username_color: Some("rebeccapurple".into()),
        display_name: Some("Somebody".into()),
        icon_role: Some(None),
    };
    let own = MessageBehaviorOverrides::default;
    let replying = MessageBehaviorOverrides {
        is_replying: Some(true),
        ..own()
    };
    let highlight = MessageBehaviorOverrides {
        is_highlight: Some(true),
        ..own()
    };
    let spaced = MessageBehaviorOverrides {
        message_group_spacing: Some(7.0),
        ..own()
    };
    let menu = MessageBehaviorOverrides {
        disable_context_menu_tracking: true,
        context_menu_open: true,
        ..own()
    };
    let unknown = MessageBehaviorOverrides {
        force_unknown_message_type: Some(true),
        ..own()
    };
    let settings = MessagePreviewContext::Settings;
    jsx! { <>
        <SVGMasks />
        <ChannelMessage channel={&channel} message={&first} behaviorOverrides={replying} />
        <ChannelMessage channel={&channel} message={&first} behaviorOverrides={highlight} />
        <ChannelMessage channel={&channel} message={&first} isJumpTarget idPrefix="mine" removeTopSpacing />
        <ChannelMessage channel={&channel} message={&first} previewContext={settings} previewOverrides={overrides.clone()} />
        <ChannelMessage channel={&channel} message={&first} previewContext={settings} previewOverrides={overrides} compact={true}
            behaviorOverrides={spaced} />
        <ChannelMessage channel={&channel} message={&first} previewContext={MessagePreviewContext::ListPopout}
            onHeadingActivate={Callback::new(|()| log("heading"))} suppressMessageActions />
        <ChannelMessage channel={&channel} message={&first} behaviorOverrides={menu} />
        <ChannelMessage channel={&channel} message={mine} behaviorOverrides={unknown} />
        <ChannelMessage channel={&channel} message={second} shouldGroup prevMessage={first.clone()} isJumpTarget />
    </> }
}

fn editing() -> Node {
    use_stores();
    let compact = use_state(|| false);
    let message = messages("user")[4].clone();
    use_memo((), || {
        message_edit().start_editing(message.channel_id, message.id, "x")
    });
    let on_edit = use_callback((), |node: HtmlElement| {
        log(format!(
            "edit {}",
            node.get_attribute("data-message-id").unwrap_or_default()
        ));
    });
    jsx! { <>
        <SVGMasks />
        <ChannelMessage channel={channel_of(&message)} message={message} compact={compact.get()} onEdit={on_edit} />
        <button type="button" id="compact" onClick={move || compact.toggle()}>"compact"</button>
    </> }
}

fn blocked() -> Node {
    use_stores();
    let (shown, compact) = (use_state(|| false), use_state(|| false));
    let list = messages("blocked");
    let channel = channel_of(&list[0]);
    let stream = create_channel_stream(&list, StreamOptions::default());
    let items = stream
        .iter()
        .find(|item| item.kind.is_collapsed_group())
        .map(|item| item.items().to_vec())
        .unwrap_or_default();
    let reveal = use_callback((), move |id: Option<Id>| {
        log(format!("reveal {}", text(id).unwrap_or("null".into())));
        shown.set(id.is_some());
    });
    let folded = [CollapsedVariant::Blocked, CollapsedVariant::Spammer].map(|variant| jsx! {
        <BlockedMessageGroups key={format!("{variant:?}")} channel={&channel} messageGroups={items.clone()} revealed={shown.get()}
            compact={compact.get()} messageGroupSpacing={16.0} variant={variant} hasUnread={variant == CollapsedVariant::Spammer}
            onReveal={&reveal} />
    });
    jsx! { <>
        <SVGMasks />
        {folded.to_vec()}
        <button type="button" id="compact" onClick={move || compact.toggle()}>"compact"</button>
    </> }
}

// ---- many made-up lists ----

fn random(seed: u32) -> impl Fn() -> u32 {
    let seed = Cell::new(seed);
    move || {
        let now = seed.get().wrapping_add(0x6d2b_79f5);
        seed.set(now);
        let mut t = (now ^ (now >> 15)).wrapping_mul(1 | now);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        t ^ (t >> 14)
    }
}

const TYPES: [u32; 14] = [0, 0, 0, 0, 0, 0, 19, 7, 6, 3, 99, 18, 1, 46];
const GAPS: [f64; 8] = [1.0, 50.0, 419.0, 420.0, 421.0, 900.0, 40000.0, 90000.0];

fn describe(item: &ChannelStreamItem, pad: &str) -> String {
    let kind = match item.kind {
        ChannelStreamType::Message => "MESSAGE",
        ChannelStreamType::MessageGroupBlocked => "MESSAGE_GROUP_BLOCKED",
        ChannelStreamType::MessageGroupIgnored => "MESSAGE_GROUP_IGNORED",
        ChannelStreamType::MessageGroupSpammer => "MESSAGE_GROUP_SPAMMER",
        ChannelStreamType::Divider => "DIVIDER",
    };
    let content = match &item.content {
        StreamContent::Message(message) => message.id.to_string(),
        StreamContent::Text(text) => text.to_string(),
        StreamContent::Items(items) => {
            let inside: String = items
                .iter()
                .map(|item| describe(item, &format!("{pad}  ")))
                .collect();
            format!("[\n{inside}{pad}]")
        }
    };
    let is = |is: bool| yes(is).map(str::to_owned);
    let marks = [
        ("groupId", text(item.group_id)),
        ("key", text(item.key)),
        ("flashKey", item.flash_key.map(|key| key.to_string())),
        ("jumpTarget", is(item.jump_target)),
        ("hasUnread", is(item.has_unread)),
        ("unreadId", text(item.unread_id)),
        (
            "contentKey",
            item.content_key.as_ref().map(|key| key.to_string()),
        ),
        (
            "showUnreadDividerBefore",
            is(item.show_unread_divider_before),
        ),
    ];
    let marks: Vec<String> = marks
        .into_iter()
        .filter_map(|(name, value)| Some(format!("{name}={}", value?)))
        .collect();
    format!("{pad}{kind} {content} {}\n", marks.join(" "))
}

fn made_up(n: u32, known: &Known) -> String {
    let next = random(n * 7919 + 1);
    let below = |most: usize| next() as usize % most;
    let mut people = vec![known.me.clone()];
    people.extend(known.users.iter().cloned());
    people.push(wire::User {
        id: Id(1000000000000000077),
        username: Is("spam".into()),
        flags: Is(64),
        ..known.users[0].clone()
    });
    let mut time = 1772366400000.0 + below(86400) as f64 * 1000.0;
    let mut made: Vec<Rc<Message>> = Vec::new();
    let mut author = below(people.len());
    let count = 1 + below(24);
    for i in 0..count {
        time += GAPS[below(GAPS.len())] * 1000.0;
        if below(3) == 0 {
            author = below(people.len());
        }
        // Drawn in the order of the original's object.
        let is_webhook = below(9) == 0;
        let mut own = people[author].clone();
        if is_webhook {
            own.username = Is(["x", "y"][below(2)].into());
        }
        let kind = TYPES[below(TYPES.len())];
        let flags = if below(6) == 0 {
            4096
        } else if below(15) == 0 {
            2
        } else {
            0
        };
        let mention_everyone = below(8) == 0;
        let mentions = if below(8) == 0 {
            vec![known.me.clone()]
        } else {
            Vec::new()
        };
        let message = wire::Message {
            id: Id((((time - 1420070400000.0) as u64) << 22) + i as u64),
            channel_id: Id(3000000000000000001),
            author: Is(own),
            r#type: Is(kind),
            flags: Is(flags),
            webhook_id: if is_webhook { Is(Id(7)) } else { Field::Absent },
            mention_everyone: Is(mention_everyone),
            mentions: Is(mentions),
            content: Is("x".into()),
            timestamp: Is(wire::When::from_ms(time)),
            ..Default::default()
        };
        made.push(Rc::new(Message::with_options(
            &message,
            MessageOptions {
                skip_user_cache: true,
                ..Default::default()
            },
        )));
    }
    let some = || {
        if below(3) == 0 {
            Some(made[below(made.len())].id)
        } else {
            None
        }
    };
    let destination_id = some();
    let highlight = below(2) == 0;
    let ticket = Some(1 + below(5) as u32);
    let options = StreamOptions {
        jump: StreamJump {
            destination_id,
            highlight,
            ticket,
        },
        oldest_unread_message_id: some(),
        treat_spam: below(2) == 0,
        hide_blocked: below(3) == 0,
    };
    let stream: String = create_channel_stream(&made, options)
        .iter()
        .map(|item| describe(item, ""))
        .collect();
    format!("{n}\n{stream}")
}

fn grouping() -> Node {
    use_stores();
    let lists: Vec<Node> = KNOWN.with(|known| {
        (0..400)
            .map(|n| jsx!(<pre key={n.to_string()}>{made_up(n, known)}</pre>))
            .collect()
    });
    jsx! { <div style={style! { "height" => px(200), "overflow" => "hidden" }}>{lists}</div> }
}
