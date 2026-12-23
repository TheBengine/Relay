// SPDX-License-Identifier: AGPL-3.0-or-later

//! What can be done with the messages of `gallery/texts/actions.json`.

use crate::{log, Scene};
use area_messages::row::ChannelMessage;
use base::{wire, Str};
use host::http::{Body, Outgoing, Reply};
use serde::Deserialize;
use state::messaging::message_commands::show_delete_confirmation;
use state::slots::{self, MenuFor, MessageActionBar, MessageMenu, Speech};
use state::{channels, guild_members, guilds, message_edit, message_reply, permission, thread_guilds, user_settings, users, Channel, Message};
use std::collections::BTreeMap;
use std::rc::Rc;
use ui::accessibility::{accessibility, AccessibilityPatch};
use ui::action_menu::{ContextMenu, MenuGroup, MenuItem};
use ui::commands::context_menu_commands::{self, open_from_event};
use ui::commands::modal_commands;
use ui::components::SVGMasks;
use ui::dialogs::ModalStack;
use ui::toast::Toasts;
use ui_base::popover::Popouts;
use view::prelude::*;

pub const SCENES: &[Scene] = &[
    ("actions/bar", || rows(&["own", "other", "pinned", "files", "quiet", "group"])),
    ("actions/bar-unsent", || rows(&["sending", "failed"])),
    ("actions/bar-shift", || rows(&["own", "other", "pinned", "quiet"])),
    ("actions/bar-hover", || rows(&["own", "other"])),
    ("actions/bar-keys", || rows(&["other", "own"])),
    ("actions/bar-more", || rows(&["other", "own"])),
    ("actions/bar-only-more", || with_setting(only_more, &["own", "other"])),
    ("actions/bar-no-quick", || with_setting(no_quick, &["own", "other"])),
    ("actions/bar-picker", || rows(&["other"])),
    ("actions/bar-commands", || rows(&["own", "other", "pinned"])),
    ("actions/menu-own", || rows(&["own"])),
    ("actions/menu-other", || rows(&["other"])),
    ("actions/menu-quiet", || rows(&["quiet", "group"])),
    ("actions/menu-files", || page(list(&["files", "link"], Some("https://example.com/a.png")))),
    ("actions/menu-unsent", || rows(&["failed", "sending"])),
    ("actions/menu-shortcuts", || with_setting(shortcuts, &["other", "own"])),
    ("actions/menu-developer", || with_setting(developer, &["other", "own"])),
    ("actions/menu-reactions", || rows(&["other"])),
    ("actions/menu-selection", || rows(&["own", "other"])),
    ("actions/menu-commands", || rows(&["own", "other"])),
    ("actions/delete", || rows(&["own", "long"])),
    ("actions/pin", || rows(&["pinned", "files"])),
    ("actions/in-list", in_list),
];

#[derive(Deserialize)]
struct Known {
    me: wire::User,
    users: Vec<wire::User>,
    guilds: Vec<wire::GuildReady>,
    group: wire::Channel,
    messages: BTreeMap<String, wire::Message>,
}
thread_local! {
    static KNOWN: Known = serde_json::from_str(include_str!("../../../gallery/texts/actions.json")).expect("messages of the gallery");
}

/// What `gallery/original/stand_ins.tsx` draws for other areas.
fn fill_slots() {
    area_channels::register();
    crate::messages::fill_slots();
    area_pickers::register();
    area_messages::register();
    area_actions::register();
    fn about(what: &'static str, MenuFor { about, on_close }: MenuFor<Str>) -> Node {
        let click = move || {
            log(format!("{what} {about}"));
            on_close.run();
        };
        jsx! { <MenuGroup><MenuItem onClick={click}>{what}</MenuItem></MenuGroup> }
    }
    slots::WEB_SEARCH_MENU_ITEMS.fill(|asked| about("Search the web", asked));
    slots::TRANSLATE_MENU_ITEMS.fill(|asked| about("Translate", asked));
    slots::OPEN_CREATE_THREAD.fill(|(channel, message)| {
        log(format!("thread {} {}", channel.id, message.map(|message| message.id.to_string()).unwrap_or_default()));
    });
    slots::REPORT_MESSAGE.fill(|asked| log(format!("report {}", asked.message.id)));
    slots::TOAST.fill(|toast| {
        ui::commands::toast_commands::success(toast.text);
    });
    slots::SPEECH.fill(|()| Speech { is_ready: true, is_speaking: false });
}

/// The stores as after signing in, made anew for each scene: others have their own.
fn use_stores() {
    use_memo((), || {
        ::markdown::start();
        crate::menus::start();
        fill_slots();
        host::http::answer_with(answer);
        let _ = main().remove_attribute("data-asked");
        KNOWN.with(|known| {
            crate::messages::configure();
            crate::messages::be(&known.me);
            users().cache_users(&known.users);
            guilds().handle_gateway_ready(&known.guilds);
            let mut all: Vec<&wire::Channel> = known.guilds.iter().flat_map(|guild| guild.channels.value().into_iter().flatten()).collect();
            all.push(&known.group);
            channels().handle_gateway_ready(&all);
            guild_members().handle_gateway_ready(&known.guilds, false);
            thread_guilds().handle_gateway_ready(&known.guilds);
            permission().handle_gateway_ready();
        });
    });
    use_effect((), || || {
        modal_commands::pop_all();
        context_menu_commands::close();
        message_edit().stop_editing(message_of("own").1.id);
    });
}

fn main() -> web::Element {
    dom::document().query_selector("main").ok().flatten().expect("the place of the scenes")
}

/// What is asked of the server stands in the page.
fn answer(asked: &Outgoing) -> Reply {
    let body = match &asked.body {
        Body::Json(body) => body.to_string(),
        _ => String::new(),
    };
    let before = main().get_attribute("data-asked").unwrap_or_default();
    let _ = main().set_attribute("data-asked", &format!("{before}{} {} {body}; ", asked.method.name(), asked.path));
    Reply::of(200, serde_json::json!([]))
}

fn message_of(name: &str) -> (Rc<Message>, Rc<Channel>) {
    let message = KNOWN.with(|known| Rc::new(Message::new(&known.messages[name])));
    let channel = channels().get_channel(message.channel_id).expect("a channel of the gallery");
    (message, channel)
}

#[component]
fn Row(name: &'static str, link_url: Option<Str>) -> Node {
    let (message, channel) = use_memo((), || message_of(name));
    let remove = with!((message) move |bypass: bool| {
        if bypass {
            state::messaging::message_commands::remove(message.channel_id, message.id);
        } else {
            show_delete_confirmation(&message, None, true);
        }
    });
    let open = with!((message, channel) move |event: MouseEvent| {
        let menu = with!((message, channel, link_url) move |on_close: Callback| slots::MESSAGE_MENU.call(MessageMenu {
            message: message.clone(),
            source_channel: Some(channel.clone()),
            on_delete: None,
            on_close,
            link_url: link_url.clone(),
            inline_media_items: None,
            media_links: None,
            inline_sticker_items: None,
            media_submenu: None,
            hide_reply: false,
        }));
        open_from_event(&event, menu, Default::default());
    });
    let reply = message_reply().get_replying_message(channel.id).filter(|reply| reply.message_id == message.id);
    let is_edited = message_edit().get_editing_message_id(channel.id) == Some(message.id);
    let look = style! { "position" => "relative", "height" => px(60), "margin" => "30px 0" };
    jsx! {
        <div role="article" data-flx-action-bar="" data-flx-action-bar-active="" id={format!("row-{name}")} tabIndex={0} data-channel-id={channel.id.to_string()}
            data-message-id={message.id.to_string()} onContextMenu={open} style={look}>
            <p style={style! { "user-select" => "text" }}>{&message.content}</p>
            {slots::MESSAGE_ACTION_BAR.call(MessageActionBar {
                message: message.clone(),
                channel: channel.clone(),
                is_active: true,
                handle_delete: Callback::new(remove),
                on_popout_toggle: Callback::new(|open: bool| log(format!("popout {open}"))),
            })}
            <i>{is_edited.then_some("edited")}" "{reply.map(|reply| format!("answered {}", reply.mentioning))}</i>
        </div>
    }
}

fn list(names: &[&'static str], link_url: Option<&'static str>) -> Vec<Node> {
    names.iter().map(|name| jsx! { <Row key={*name} name={*name} linkUrl={link_url.map(Str::from)} /> }).collect()
}
#[component]
fn Page(children: Node) -> Node {
    use_stores();
    jsx! { <><SVGMasks />{children}<Popouts /><ContextMenu /><Toasts /><ModalStack /></> }
}
fn page(rows: Vec<Node>) -> Node {
    jsx! { <Page>{rows}</Page> }
}
fn rows(names: &[&'static str]) -> Node {
    page(list(names, None))
}

fn only_more(on: bool) {
    accessibility().update_settings(AccessibilityPatch { show_message_action_bar_only_more_button: Some(on), ..Default::default() });
}
fn no_quick(on: bool) {
    accessibility().update_settings(AccessibilityPatch { show_message_action_bar_quick_reactions: Some(!on), ..Default::default() });
}
fn shortcuts(on: bool) {
    accessibility().update_settings(AccessibilityPatch { show_context_menu_shortcuts: Some(on), ..Default::default() });
}
fn developer(on: bool) {
    let settings = wire::UserSettings { developer_mode: wire::Field::Is(on), ..Default::default() };
    user_settings().update_user_settings(&settings, true);
}
fn with_setting(set: fn(bool), names: &'static [&'static str]) -> Node {
    use_memo((), || set(true));
    use_effect((), move || move || set(false));
    rows(names)
}

/// The real rows, whose menu knows the link under the mouse.
fn in_list() -> Node {
    #[component]
    fn Rows() -> Node {
        let row = |name: &&'static str| {
            let (message, channel) = message_of(name);
            jsx! { <ChannelMessage key={*name} channel={channel} message={message} /> }
        };
        jsx! { <>{["own", "other", "quiet"].iter().map(row).collect::<Vec<_>>()}</> }
    }
    page(vec![jsx! { <Rows /> }])
}
