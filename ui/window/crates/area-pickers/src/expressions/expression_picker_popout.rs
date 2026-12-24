// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/components/popouts/ExpressionPickerPopout.tsx

use crate::channel::emoji_picker::emoji_picker::EmojiPicker;
use crate::channel::emoji_picker::emoji_picker_constants::{EMOJI_GRID_SCROLLER_PADDING_WIDTH, EMOJI_GRID_TRACK_WIDTH};
use crate::channel::pickers::gif::gif_picker::GifPicker;
use crate::channel::pickers::memes::memes_picker::MemesPicker;
use crate::channel::sticker_picker::stickers_picker::StickersPicker;
use base::{tr, Id};
use css::ExpressionPickerPopout as styles;
use host::storage::keys::UI_EXPRESSION_PICKER_SIZE;
use state::component_bus::{ExpressionTab, STICKER_SELECT};
use state::emoji::emoji::EmojiUsageHistory;
use state::emoji::emoji_types::FlatEmoji;
use state::expressions::guild_sticker::GuildSticker;
use state::expressions::sticker_send_utils::{set_pending_sticker, should_set_pending_sticker};
use state::{expression_picker, runtime_config};
use std::rc::Rc;
use ui::tabs::tab_keyboard_navigation::{get_next_tab_index, get_tab_navigation_direction, TabListOrientation};
use ui_base::panes::{
    use_resizable_pane, PaneSize, ResizablePaneHandles, ResizablePaneWidthSnap, ResizeEdge, UseResizablePaneOptions,
};
use ui_base::theme::rem_from_px;
use view::prelude::*;

const EXPRESSION_PICKER_CATEGORY_RAIL_WIDTH: f64 = 46.0;
const EXPRESSION_PICKER_BORDER_WIDTH: f64 = 1.0;
const EXPRESSION_PICKER_GRID_CHROME_WIDTH: f64 = EXPRESSION_PICKER_CATEGORY_RAIL_WIDTH
    + EXPRESSION_PICKER_BORDER_WIDTH * 2.0
    + EMOJI_GRID_SCROLLER_PADDING_WIDTH * 2.0;
const EXPRESSION_PICKER_MIN_SIZE: PaneSize = PaneSize { width: 360.0, height: 360.0 };
const ROLE_ICON_PICKER_COLUMNS: f64 = 8.0;
const ROLE_ICON_PICKER_SIZE: PaneSize = PaneSize {
    width: EXPRESSION_PICKER_GRID_CHROME_WIDTH + EMOJI_GRID_TRACK_WIDTH * ROLE_ICON_PICKER_COLUMNS,
    height: EXPRESSION_PICKER_MIN_SIZE.height,
};

static EXPRESSION_PICKER_HEADER: Context<Option<web::Element>> = Context::new(|| None);

/// Draws in the head of the popout around it.
#[component]
pub fn ExpressionPickerHeaderPortal(children: Node) -> Node {
    use_context(&EXPRESSION_PICKER_HEADER).map(|header| portal(children, &header)).into_node()
}

/// Whether there is such a head.
pub fn use_has_expression_picker_header() -> bool {
    use_context(&EXPRESSION_PICKER_HEADER).is_some()
}

pub const ALL_TABS: &[ExpressionTab] =
    &[ExpressionTab::Gifs, ExpressionTab::Memes, ExpressionTab::Stickers, ExpressionTab::Emojis];

fn id_and_label(tab: ExpressionTab) -> (&'static str, &'static str) {
    match tab {
        ExpressionTab::Gifs => ("gifs", "GIFs"),
        ExpressionTab::Memes => ("memes", "Media"),
        ExpressionTab::Stickers => ("stickers", "Stickers"),
        ExpressionTab::Emojis => ("emojis", "Emojis"),
    }
}

fn resize_label(edge: ResizeEdge) -> Str {
    match edge {
        ResizeEdge::Top => tr!("Resize expression picker from the top edge"),
        ResizeEdge::Bottom => tr!("Resize expression picker from the bottom edge"),
        ResizeEdge::Left => tr!("Resize expression picker from the left edge"),
        ResizeEdge::Right => tr!("Resize expression picker from the right edge"),
        ResizeEdge::TopLeft => tr!("Resize expression picker from top left"),
        ResizeEdge::TopRight => tr!("Resize expression picker from top right"),
        ResizeEdge::BottomLeft => tr!("Resize expression picker from bottom left"),
        ResizeEdge::BottomRight => tr!("Resize expression picker from bottom right"),
    }
}

fn select_sticker(channel_id: Id, sticker: Rc<GuildSticker>) {
    if rx::untracked(|| should_set_pending_sticker(channel_id)) {
        set_pending_sticker(channel_id, &sticker);
    } else {
        STICKER_SELECT.dispatch(sticker);
    }
}

fn set_selected_tab(tab: ExpressionTab) {
    rx::untracked(|| {
        let picker = expression_picker();
        if let Some(channel_id) = picker.channel_id().filter(|_| tab != picker.selected_tab()) {
            picker.toggle(channel_id, tab);
        }
    });
}

/// The window with emojis, GIFs, saved media and stickers.
#[component]
pub fn ExpressionPickerPopout(
    channel_id: Option<Id>,
    role_icon_guild_id: Option<Id>,
    #[default(EmojiUsageHistory::General)] usage_history: EmojiUsageHistory,
    /// With whether Shift is held, which leaves the window open.
    on_emoji_select: Callback<(Rc<FlatEmoji>, bool)>,
    on_close: Option<Callback>,
    #[default(ALL_TABS)] visible_tabs: &'static [ExpressionTab],
) -> Node {
    let gif_enabled = runtime_config().gif_enabled();
    let is_shown = |tab: &ExpressionTab| *tab != ExpressionTab::Gifs || gif_enabled;
    let tabs: Rc<[ExpressionTab]> = visible_tabs.iter().copied().filter(is_shown).collect();
    let selected_tab = expression_picker().selected_tab();
    let shown_tab = tabs.iter().copied().find(|tab| *tab == selected_tab).or(tabs.first().copied());
    let container = use_ref(|| None::<HtmlElement>);
    let pane = use_resizable_pane(
        container,
        UseResizablePaneOptions {
            storage_key: UI_EXPRESSION_PICKER_SIZE,
            default_size: PaneSize { width: 592.0, height: 690.0 },
            min_size: EXPRESSION_PICKER_MIN_SIZE,
            width_snap: Some(ResizablePaneWidthSnap {
                step: EMOJI_GRID_TRACK_WIDTH,
                offset: EXPRESSION_PICKER_GRID_CHROME_WIDTH,
            }),
            viewport_padding: 16.0,
            resizing_class_name: "expression-picker-resizing",
            cursor_property: "--expression-picker-resize-cursor",
        },
    );
    use_effect((), move || {
        let input = container.get().and_then(|container| container.query_selector(r#"input[type="text"]"#).ok()?);
        if let Some(input) = input {
            let _ = input.unchecked_ref::<HtmlElement>().focus();
        }
    });
    let handle_emoji_select = use_callback(
        (on_emoji_select.clone(), on_close.clone()),
        with!((on_close) move |(emoji, shift): (Rc<FlatEmoji>, bool)| {
            on_emoji_select.call((emoji, shift));
            if let Some(on_close) = on_close.as_ref().filter(|_| !shift) {
                on_close.run();
            }
        }),
    );
    let tab_key_down = with!((tabs) move |event: KeyboardEvent, tab: ExpressionTab| {
        let Some(current) = tabs.iter().position(|of| *of == tab) else { return };
        let Some(direction) = get_tab_navigation_direction(&event.key(), TabListOrientation::Horizontal) else { return };
        let next = get_next_tab_index(Some(current), tabs.len(), direction).and_then(|index| tabs.get(index));
        let Some(next) = next.copied() else { return };
        event.prevent_default();
        event.stop_propagation();
        set_selected_tab(next);
        std::mem::forget(Frame::next(move |_| {
            let id = id_and_label(next).0;
            let tab = container.get().and_then(|container| container.query_selector(&format!("[role=tab]#{id}")).ok()?);
            if let Some(tab) = tab {
                let _ = tab.unchecked_ref::<HtmlElement>().focus();
            }
        }));
    });
    let is_role_icon_picker = role_icon_guild_id.is_some();
    let size = if is_role_icon_picker { ROLE_ICON_PICKER_SIZE } else { pane.size() };
    let header = use_state(|| None::<web::Element>);
    let show_tabs = tabs.len() > 1;
    let tab_buttons = tabs.iter().copied().map(|tab| {
        let is_selected = shown_tab == Some(tab);
        let (id, label) = id_and_label(tab);
        jsx! {
            <button key={id} id={id} role="tab" type="button" aria-selected={is_selected}
                tabIndex={if is_selected { 0 } else { -1 }}
                className={cx![styles::tab, if is_selected { styles::tabActive } else { styles::tabInactive }]}
                onClick={move || set_selected_tab(tab)}
                onKeyDown={with!((tab_key_down) move |event: KeyboardEvent| tab_key_down(event, tab))}
                data-flx="expressions.expression-picker-popout.tab.button">{label}</button>
        }
    });
    let page = match shown_tab {
        Some(ExpressionTab::Emojis) => jsx! {
            <EmojiPicker channelId={channel_id} roleIconGuildId={role_icon_guild_id} usageHistory={usage_history}
                handleSelect={handle_emoji_select} />
        },
        Some(ExpressionTab::Gifs) => jsx! { <GifPicker onClose={on_close} /> },
        Some(ExpressionTab::Memes) => jsx! { <MemesPicker onClose={on_close} /> },
        Some(ExpressionTab::Stickers) => {
            let select = move |(sticker, shift): (Rc<GuildSticker>, bool)| {
                let Some(channel_id) = channel_id else { return };
                select_sticker(channel_id, sticker);
                if let Some(on_close) = on_close.as_ref().filter(|_| !shift) {
                    on_close.run();
                }
            };
            jsx! { <StickersPicker channelId={channel_id} handleSelect={select} /> }
        }
        None => Node::Empty,
    };
    let body = jsx! {
        <div ref={container}
            className={cx![styles::container, if show_tabs { styles::containerWithTabs } else { styles::containerNoTabs }]}
            style={style! { "width" => rem_from_px(size.width), "height" => rem_from_px(size.height) }}
            data-flx="expressions.expression-picker-popout.container">
            <div className={styles::header} data-flx="expressions.expression-picker-popout.header">
                {show_tabs.then(|| jsx! {
                    <nav className={styles::nav} data-flx="expressions.expression-picker-popout.nav">
                        <div className={styles::tabList} role="tablist" aria-label={tr!("Expression picker categories")}
                            data-flx="expressions.expression-picker-popout.tab-list">
                            {tab_buttons.collect::<Vec<_>>()}
                        </div>
                    </nav>
                })}
                <div ref={use_callback((), move |node: Option<web::Element>| header.set(node))}
                    className={styles::headerPortal} data-flx="expressions.expression-picker-popout.header-portal" />
            </div>
            <div className={styles::content} data-flx="expressions.expression-picker-popout.content">{page}</div>
            {(!is_role_icon_picker).then(|| jsx! {
                <ResizablePaneHandles pane={pane} label={resize_label as fn(ResizeEdge) -> Str} />
            })}
        </div>
    };
    EXPRESSION_PICKER_HEADER.provide(header.get(), body)
}
