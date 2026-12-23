// SPDX-License-Identifier: AGPL-3.0-or-later

//! The pickers of `area-pickers`, with the communities of `gallery/texts/pickers.json`.

use area_pickers::expressions::emoji_picker_popout::EmojiPickerPopout;
use area_pickers::expressions::expression_picker_popout::ExpressionPickerPopout;
use base::{wire, Id};
use serde::Deserialize;
use state::app::runtime_config_snapshot::runtime_snapshot_from_discovery;
use state::component_bus::ExpressionTab;
use state::emoji::emoji::EmojiUsageHistory;
use state::emoji::emoji_types::FlatEmoji;
use std::cell::Cell;
use std::rc::Rc;
use ui::action_menu::ContextMenu;
use ui_base::floating::Placement;
use ui_base::popover::{Popout, PopoutAnimation, PopoutRender, Popouts};
use view::prelude::*;

pub const SCENES: &[super::Scene] = &[
    ("pickers/emojis", || all(ExpressionTab::Emojis)),
    ("pickers/emojis-search", || all(ExpressionTab::Emojis)),
    ("pickers/emojis-size", || all(ExpressionTab::Emojis)),
    ("pickers/emojis-only", || {
        page(|on_close| {
            jsx! {
                <EmojiPickerPopout usageHistory={EmojiUsageHistory::Reaction} handleSelect={picked()} onClose={on_close} />
            }
        })
    }),
    ("pickers/role-icon", || {
        page(|on_close| {
            jsx! {
                <EmojiPickerPopout roleIconGuildId={Id(5000000000000000001)} handleSelect={picked()} onClose={on_close} />
            }
        })
    }),
];

#[derive(Deserialize)]
struct Texts {
    guilds: Vec<wire::GuildReady>,
}

fn fill() {
    thread_local!(static FILLED: Cell<bool> = const { Cell::new(false) });
    if FILLED.replace(true) {
        return;
    }
    area_pickers::register();
    ui_base::state::layer_manager().init();
    let origin = dom::window().location().origin().unwrap_or_default();
    let endpoints = [
        ("api", "/api"),
        ("api_client", "/api"),
        ("api_public", "/api"),
        ("media", "/media"),
        ("static_cdn", "/static"),
        ("marketing", ""),
        ("admin", "/admin"),
        ("invite", "/invite"),
        ("gift", "/gift"),
        ("webapp", ""),
    ];
    let mut endpoints: serde_json::Map<_, _> =
        endpoints.iter().map(|(name, path)| (name.to_string(), format!("{origin}{path}").into())).collect();
    endpoints.insert("gateway".into(), origin.replacen("http", "ws", 1).into());
    let mut document: serde_json::Value =
        serde_json::from_str(include_str!("../../../gallery/texts/discovery.json")).expect("the answer of a server");
    document["endpoints"] = endpoints.into();
    let snapshot = runtime_snapshot_from_discovery(&document.to_string()).expect("a snapshot");
    state::runtime_config().apply_snapshot(snapshot).expect("a known version");
    let texts: Texts = serde_json::from_str(include_str!("../../../gallery/texts/pickers.json")).expect("communities");
    texts.guilds.iter().for_each(|guild| state::guilds().handle_guild_create(guild));
    state::guild_list().handle_gateway_ready(&texts.guilds);
    state::emoji().handle_gateway_ready(&texts.guilds);
    state::emoji_sticker().handle_gateway_ready(&texts.guilds);
}

fn picked() -> Callback<(Rc<FlatEmoji>, bool)> {
    Callback::new(|(emoji, shift): (Rc<FlatEmoji>, bool)| super::log(format!("{} {shift}", emoji.name)))
}

fn page(shown: fn(Callback) -> Node) -> Node {
    fill();
    let render = move |popout: PopoutRender| shown(popout.on_close);
    let button = style! { "position" => "absolute", "right" => px(40), "bottom" => px(10) };
    jsx! {
        <div style={style! { "width" => px(1000), "height" => px(760), "position" => "relative" }}>
            <Popout position={Placement::TOP_END} animationType={PopoutAnimation::None} offsetCrossAxis={16.0}
                disableBackdrop={true} render={render}>
                <button id="open" type="button" style={button}>"Open"</button>
            </Popout>
            <Popouts />
            <ContextMenu />
        </div>
    }
}

fn all(tab: ExpressionTab) -> Node {
    const CHANNEL: Id = Id(3000000000000000009);
    use_memo((), move || {
        state::expression_picker().open(CHANNEL, Some(tab));
        state::expression_picker().close();
    });
    page(|on_close| jsx! { <ExpressionPickerPopout channelId={CHANNEL} onEmojiSelect={picked()} onClose={on_close} /> })
}
