// SPDX-License-Identifier: AGPL-3.0-or-later

//! The pickers of `area-pickers`, with the communities of `gallery/texts/pickers.json`.

use area_community::expressions::add_guild_sticker_modal::AddGuildStickerModal;
use area_pickers::expressions::emoji_picker_popout::EmojiPickerPopout;
use area_pickers::expressions::expression_info_card::About;
use area_pickers::expressions::expression_info_popout::ExpressionInfoPopout;
use area_pickers::expressions::expression_picker_popout::ExpressionPickerPopout;
use area_pickers::expressions::modals::meme_modals::{open_add_favorite_meme_modal, NewFavoriteMeme};
use base::{wire, Id};
use serde::Deserialize;
use shared::expressions::emoji_list_item::{EmojiListHeader, EmojiListItem, EmojiListLayout};
use shared::expressions::sticker_grid_item::StickerGridItem;
use state::app::runtime_config_snapshot::runtime_snapshot_from_discovery;
use state::component_bus::ExpressionTab;
use state::emoji::emoji::EmojiUsageHistory;
use state::emoji::emoji_types::FlatEmoji;
use state::expressions::expression_metadata_commands::ExpressionKind;
use state::expressions::favorite_gif_types::FavoriteGifEntry;
use state::expressions::guild_sticker::GuildSticker;
use std::cell::Cell;
use std::rc::Rc;
use ui::action_menu::ContextMenu;
use ui_base::floating::Placement;
use ui_base::popover::{Popout, PopoutAnimation, PopoutRender, Popouts};
use ui_base::utils::input_focus::{connect_focus_blockers, FocusBlockers};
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
    ("pickers/stickers", || all(ExpressionTab::Stickers)),
    ("pickers/stickers-search", || all(ExpressionTab::Stickers)),
    ("pickers/stickers-keys", || all(ExpressionTab::Stickers)),
    ("pickers/memes", || all(ExpressionTab::Memes)),
    ("pickers/memes-search", || all(ExpressionTab::Memes)),
    ("pickers/memes-keys", || all(ExpressionTab::Memes)),
    ("pickers/memes-change", || all(ExpressionTab::Memes)),
    ("pickers/gifs", || all(ExpressionTab::Gifs)),
    ("pickers/gifs-search", || all(ExpressionTab::Gifs)),
    ("pickers/gifs-keys", || all(ExpressionTab::Gifs)),
    ("pickers/gifs-change", || all(ExpressionTab::Gifs)),
    ("pickers/info", info),
    ("pickers/community-emojis", || community(true)),
    ("pickers/community-emojis-rename", || community(true)),
    ("pickers/community-stickers", || community(false)),
    ("pickers/community-stickers-edit", || community(false)),
    ("pickers/add-sticker", add_sticker),
    ("pickers/save-media", || {
        fill();
        refill();
        let new = NewFavoriteMeme {
            channel_id: Id(3000000000000000001),
            message_id: Id(9000000000000000001),
            attachment_id: Some(Id(8100000000000000001)),
            embed_index: None,
            default_name: "cat".into(),
            default_alt_text: "A cat".into(),
        };
        super::dialogs::page(vec![("save", Box::new(move || open_add_favorite_meme_modal(new.clone())))])
    }),
];

#[derive(Deserialize)]
struct Texts {
    guilds: Vec<wire::GuildReady>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    memes: Vec<wire::FavoriteMeme>,
    favorite_gifs: Vec<FavoriteGifEntry>,
}

fn origin() -> String {
    dom::window().location().origin().unwrap_or_default()
}

fn refill() {
    let text = include_str!("../../../gallery/texts/saved.json").replace("\"@/", &format!("\"{}/", origin()));
    let saved: Saved = serde_json::from_str(&text).expect("saved media");
    state::favorite_memes().load_favorite_memes(&saved.memes);
    state::favorite_gif().replace_all(&saved.favorite_gifs);
}

fn info() -> Node {
    fill();
    let one = |id: &'static str, about: About, name: &'static str| {
        let preview_url = Str::from(format!("{}/media/stickers/7", origin()));
        jsx! {
            <ExpressionInfoPopout about={about} label={Str::from(name)} displayName={Str::from(name)} previewUrl={preview_url}>
                <button type="button" id={id} style={style! { "margin-right" => px(20) }}>{id}</button>
            </ExpressionInfoPopout>
        }
    };
    let custom = |kind, id, guild| About::Custom(kind, Id(id), guild);
    jsx! {
        <div style={style! { "padding-top" => px(100) }}>
            {one("plain", About::DefaultEmoji, ":tada:")}
            {one("own", custom(ExpressionKind::Emoji, 1600000000000000001, Some(Id(5000000000000000001))), ":blob:")}
            {one("open", custom(ExpressionKind::Sticker, 7990000000000000001, None), "Open one")}
            {one("closed", custom(ExpressionKind::Emoji, 1990000000000000001, None), ":closed:")}
            {one("gone", custom(ExpressionKind::Sticker, 7990000000000000009, None), "Gone one")}
            <Popouts />
            {super::dialogs::page(Vec::new())}
        </div>
    }
}

fn fill() {
    thread_local!(static FILLED: Cell<bool> = const { Cell::new(false) });
    if FILLED.replace(true) {
        return;
    }
    area_pickers::register();
    ui_base::state::layer_manager().init();
    connect_focus_blockers(FocusBlockers {
        has_modal_open: Rc::new(ui::commands::modal_commands::has_modal_open),
        has_popouts_open: Rc::new(|| !ui_base::state::popouts().in_document(&dom::document()).is_empty()),
        is_media_viewer_open: Rc::new(|| false),
        is_quick_switcher_open: Rc::new(|| false),
    });
    let origin = origin();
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
    host::instance::apply(Rc::new(document.clone())).expect("a server");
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
    use_memo((), refill);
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
            {super::dialogs::page(Vec::new())}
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

/// A picture that must be made smaller, and a drawing that is too large.
fn add_sticker() -> Node {
    const GUILD: Id = Id(5000000000000000001);
    fill();
    let texts: serde_json::Value = serde_json::from_str(include_str!("../../../gallery/texts/sticker.json")).expect("a picture");
    let bytes = dom::window().atob(texts["png"].as_str().unwrap_or_default()).unwrap_or_default();
    let bytes: Vec<u8> = bytes.chars().map(|c| c as u32 as u8).collect();
    let file = |part: wasm_bindgen::JsValue, name: &str, kind: &str| {
        let options = web::FilePropertyBag::new();
        options.set_type(kind);
        web::File::new_with_u8_array_sequence_and_options(&js_sys::Array::of1(&part), name, &options).expect("a file")
    };
    let drawing = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"9\" height=\"9\">{}</svg>", " ".repeat(6_000_000));
    let files = [
        ("small", file(js_sys::Uint8Array::from(&bytes[..]).into(), "my cat!.png", "image/png")),
        ("large", file(js_sys::Uint8Array::from(drawing.as_bytes()).into(), "large.svg", "image/svg+xml")),
    ];
    let open = files.map(|(id, file)| -> (&'static str, Box<dyn Fn()>) {
        let open = move || {
            let file = file.clone();
            ui::commands::modal_commands::push(move || {
                jsx! { <AddGuildStickerModal guildId={GUILD} file={file.clone()} onSuccess={|| super::log("added")} /> }
            });
        };
        (id, Box::new(open))
    });
    super::dialogs::page(open.into_iter().collect())
}

/// The emojis and stickers as the settings of a community show them; the second emoji has nobody who added it.
fn community(emojis: bool) -> Node {
    const GUILD: Id = Id(5000000000000000001);
    fill();
    let texts: Texts = serde_json::from_str(include_str!("../../../gallery/texts/pickers.json")).expect("communities");
    let user = || {
        wire::Field::Is(wire::User {
            id: Id(1000000000000000002),
            username: wire::Field::Is("ada".into()),
            discriminator: wire::Field::Is("0001".into()),
            global_name: wire::Field::Is("Ada".into()),
            ..Default::default()
        })
    };
    let Some(guild) = texts.guilds.first() else { return Node::Empty };
    let shown: Vec<Node> = if emojis {
        let of = |layout, can_modify: bool, count| {
            let items = guild.emojis.value().into_iter().flatten().take(count).cloned().enumerate().map(move |(n, mut emoji)| {
                if n != 1 {
                    emoji.user = user();
                }
                let emoji = Rc::new(emoji);
                let id = emoji.id.0;
                jsx! {
                    <EmojiListItem key={id} guildId={GUILD} layout={layout} canModify={can_modify}
                        onRename={|(id, name): (Id, Str)| super::log(format!("rename {id} {name}"))}
                        onRemove={|id: Id| super::log(format!("remove {id}"))} emoji={emoji} />
                }
            });
            items.collect::<Vec<_>>()
        };
        let grid = style! { "display" => "grid", "grid-template-columns" => "repeat(6, 1fr)", "gap" => px(8) };
        vec![jsx! {
            <>
                <EmojiListHeader />
                {of(EmojiListLayout::List, true, 3)}
                {of(EmojiListLayout::List, false, 2)}
                <div style={grid}>{of(EmojiListLayout::Grid, true, 3)}{of(EmojiListLayout::Grid, false, 2)}</div>
            </>
        }]
    } else {
        let items = guild.stickers.value().into_iter().flatten().take(3).cloned().enumerate().map(|(n, mut sticker)| {
            if n != 1 {
                sticker.user = user();
            }
            let sticker = Rc::new(GuildSticker::new(GUILD, &sticker));
            let id = sticker.id.0;
            jsx! { <StickerGridItem key={id} sticker={sticker} canModify={n < 2} onUpdate={|| super::log("update")} /> }
        });
        let grid = style! { "display" => "grid", "grid-template-columns" => "repeat(4, 1fr)", "gap" => px(8) };
        vec![jsx! { <div style={grid}>{items.collect::<Vec<_>>()}</div> }]
    };
    jsx! {
        <div style={style! { "width" => px(800), "padding" => px(20) }}>
            {shown}
            <Popouts />
            <ContextMenu />
            {super::dialogs::page(Vec::new())}
        </div>
    }
}
