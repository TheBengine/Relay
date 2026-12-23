// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/MessageContextMenu.tsx

use super::message_action_menu::{use_speech, Asked, MessageMenuLines};
use super::message_action_utils::*;
use super::quick_reaction_store::use_quick_reaction_emojis;
use super::quick_reactions_row::{use_reaction_menu_emoji_src, use_reaction_menu_image_preload, QuickReactionEmoji, ReactionImage};
use super::use_kept_selection::use_kept_selection;
use base::constants::channel_constants::message_states;
use base::{tr, Str};
use css::ContextMenu as styles;
use shared::messaging::message_copy_text_utils::refresh_attachment_urls_in_text;
use state::emoji::emoji_types::FlatEmoji;
use state::messaging::reaction_utils::{get_emoji_name_with_colons, to_reaction_emoji};
use state::messaging::saved_message_commands;
use state::slots::{self, MenuFor, MessageMenu};
use state::{Channel, Message};
use std::rc::Rc;
use ui::accessibility::accessibility;
use ui::action_menu::context_menu_icons::*;
use ui::action_menu::{menu, menu_group, use_context_menu_close, DataMenuRenderer, MenuEntry, MenuGroup, MenuItem, SubMenu};
use ui::commands::text_copy_commands;
use ui::utils::platform_helpers::is_apple_platform;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

const QUICK_REACTIONS: usize = 4;
const SUBMENU_REACTIONS: usize = 16;

/// `mediaHandlers`, `mediaGroups` and the items around them, made by whoever owns what was clicked.
#[derive(Clone, PartialEq, Default)]
struct MediaItems {
    inline: Option<Node>,
    links: Option<Node>,
    submenu: Option<Node>,
}

pub fn message_menu(given: MessageMenu) -> Node {
    let MessageMenu { message, source_channel, on_delete, on_close, link_url, hide_reply, .. } = given;
    let on_delete = on_delete.unwrap_or_else(|| Callback::new(with!((message) move |bypass| request_delete_message(&message, bypass))));
    let media = MediaItems { inline: given.inline_media_items, links: given.media_links, submenu: given.media_submenu };
    jsx! {
        <MessageContextMenu message={message} sourceChannel={source_channel} onDelete={on_delete} onClose={on_close} linkUrl={link_url}
            hideReply={hide_reply} media={media} inlineStickerItems={given.inline_sticker_items} />
    }
}

/// Copies and closes the menu when that is done.
fn copy_then_close(text: Str, on_close: Callback) {
    view::spawn(async move {
        text_copy_commands::copy(&refresh_attachment_urls_in_text(&text).await, true).await;
        on_close.run();
    });
}

#[component]
fn AddReactionSubmenuItem(emoji: Rc<FlatEmoji>, on_select: Callback<Rc<FlatEmoji>>) -> Node {
    let src = use_reaction_menu_emoji_src(&emoji);
    let icon = (!src.is_empty()).then(|| jsx! {
        <span className={styles::emojiSubmenuIcon} data-flx="ui.action-menu.message-context-menu.render-emoji-preview.span--4">
            <ReactionImage className={styles::emojiSubmenuImg} src={src} alt="" draggable={false}
                data-flx="ui.action-menu.message-context-menu.render-emoji-preview.img--2" />
        </span>
    });
    let label = get_emoji_name_with_colons(&to_reaction_emoji(&emoji));
    jsx! { <MenuItem icon={icon.unwrap_or_default()} onClick={move || on_select.call(emoji.clone())}>{label}</MenuItem> }
}

#[component]
fn QuickReactionContextMenuItem(emoji: Rc<FlatEmoji>, shortcut: usize, on_react: Callback<Rc<FlatEmoji>>) -> Node {
    let shortcode = get_emoji_name_with_colons(&to_reaction_emoji(&emoji));
    let tooltip = with!((shortcode) move || jsx! {
        <div className={styles::quickReactionTooltipContent} data-flx="ui.action-menu.message-context-menu.tooltip-content.div">
            <span data-flx="ui.action-menu.message-context-menu.tooltip-content.span">{&shortcode}</span>
            <span className={styles::quickReactionTooltipHint} data-flx="ui.action-menu.message-context-menu.tooltip-content.span--2">
                {tr!("Press {shortcut} to react", shortcut = shortcut)}
            </span>
        </div>
    });
    let label = tr!("React with {emojiShortcode}", emojiShortcode = &shortcode);
    jsx! {
        <Tooltip text={tooltip} allowWhenContextMenuOpen={true}>
            <menu::Item className={styles::quickReactionItem} onClick={with!((emoji) move || on_react.call(emoji.clone()))} label={shortcode}
                aria-label={label} aria-keyshortcuts={shortcut} data-menu-shortcut={shortcut}
                data-flx="ui.action-menu.message-context-menu.quick-reaction-context-menu-item.aria-menu-item">
                <QuickReactionEmoji emoji={&emoji} />
                {accessibility().show_context_menu_shortcuts().then(|| jsx! {
                    <span className={styles::quickReactionShortcut} aria-hidden="true"
                        data-flx="ui.action-menu.message-context-menu.quick-reaction-context-menu-item.span">
                        {shortcut}
                    </span>
                })}
            </menu::Item>
        </Tooltip>
    }
}

/// `on_open_reaction_picker`: told before the bar's own picker opens.
#[component]
pub fn MessageContextMenu(
    message: Rc<Message>,
    source_channel: Option<Rc<Channel>>,
    on_close: Callback,
    on_delete: Callback<bool>,
    on_open_reaction_picker: Option<Callback>,
    link_url: Option<Str>,
    #[default(MediaItems::default())] media: MediaItems,
    inline_sticker_items: Option<Node>,
    hide_reply: bool,
) -> Node {
    let selection = use_kept_selection(&message);
    let close_menu = use_context_menu_close();
    let speech = use_speech();
    let rights = get_message_permissions(&message, source_channel.as_ref());
    let channel = rights.as_ref().map(|may| may.channel.clone()).or(source_channel);
    let is_sent = message.state == message_states::SENT;
    let can_react = is_sent && rights.as_ref().is_some_and(|may| may.can_add_reactions);
    let emojis = use_quick_reaction_emojis(channel.as_ref(), SUBMENU_REACTIONS, can_react);
    use_reaction_menu_image_preload(&emojis);
    use_effect((), || drop(saved_message_commands::ensure_all_loaded()));

    let from_media = media.inline.is_some() || media.submenu.is_some();
    let asked = Asked {
        message: &message,
        may: rights.as_ref(),
        on_close: &on_close,
        on_delete: &on_delete,
        hide_reply,
        copies_text: !from_media,
    };
    match &*message.state {
        message_states::SENDING => return Node::Empty,
        message_states::FAILED => return jsx! { <DataMenuRenderer groups={asked.failed()} /> },
        _ => {}
    }
    let react = Callback::new(with!((message) move |emoji: Rc<FlatEmoji>| {
        untracked(|| toggle_reaction(&message, &emoji));
        close_menu.run();
    }));
    let open_picker = Callback::new(with!((message, on_close) move |()| {
        if let Some(told) = &on_open_reaction_picker {
            told.run();
        }
        trigger_add_reaction(&message);
        on_close.run();
    }));
    let shows_reactions = is_sent && !message.reactions().is_empty() && !rights.as_ref().is_some_and(|may| may.is_previewing);
    let header = || {
        let quick = emojis.iter().take(QUICK_REACTIONS).enumerate().map(|(index, emoji)| jsx! {
            <QuickReactionContextMenuItem key={&emoji.name} emoji={emoji} shortcut={index + 1} onReact={&react} />
        });
        let submenu = with!((emojis, react, open_picker) move || {
            let items = emojis.iter().map(|emoji| jsx! {
                <AddReactionSubmenuItem key={format!("{}:{}", emoji.id.map(|id| id.to_string()).unwrap_or_default(), emoji.name)}
                    emoji={emoji} onSelect={&react} />
            });
            jsx! { <>
                {(!emojis.is_empty()).then(|| jsx! { <MenuGroup>{items.collect::<Vec<_>>()}</MenuGroup> })}
                <MenuGroup><MenuItem onClick={with!((open_picker) move || open_picker.run())}>{tr!("Other reaction…")}</MenuItem></MenuGroup>
            </> }
        });
        let view = with!((message) move || slots::OPEN_MESSAGE_REACTIONS.call(message.clone()));
        jsx! {
            <MenuGroup>
                {(can_react && !emojis.is_empty()).then(|| jsx! {
                    <menu::Group className={styles::quickReactionsGroup}
                        data-flx="ui.action-menu.message-context-menu.render-reactions-header.aria-menu-section">
                        {quick.collect::<Vec<_>>()}
                    </menu::Group>
                })}
                {can_react.then(|| jsx! { <SubMenu label={tr!("Add reaction")} onTriggerSelect={open_picker.clone()} render={submenu} /> })}
                {shows_reactions.then(|| jsx! {
                    <MenuItem icon={jsx! { <ViewReactionsIcon size={20} /> }} onClick={view}>{tr!("View reactions")}</MenuItem>
                })}
            </MenuGroup>
        }
    };
    let copy_selection = || {
        let copy = with!((selection, on_close) move || copy_then_close(selection.clone(), on_close.clone()));
        let keys = if is_apple_platform() { "⌘C".to_string() } else { format!("{}+C", tr!("Ctrl")) };
        let about = MenuFor { about: selection.clone(), on_close: on_close.clone() };
        jsx! { <>
            <MenuGroup><MenuItem icon={jsx! { <CopyTextIcon size={20} /> }} onClick={copy} shortcut={keys}>{tr!("Copy")}</MenuItem></MenuGroup>
            {slots::WEB_SEARCH_MENU_ITEMS.call(about)}
        </> }
    };
    let link = |url: Str| {
        let open = with!((url, on_close) move || {
            markdown::open_external_url(&url);
            on_close.run();
        });
        let copy = with!((url, on_close) move || copy_then_close(url.clone(), on_close.clone()));
        menu_group![
            MenuEntry::action(tr!("Open link"), open).icon(jsx! { <OpenLinkIcon size={20} /> }),
            MenuEntry::action(tr!("Copy link"), copy).icon(jsx! { <CopyLinkIcon size={20} /> }),
        ]
    };
    let translated: Str = if selection.is_empty() { get_effective_content(&message).trim().to_string().into() } else { selection.clone() };
    let lines = is_sent.then(|| asked.lines(speech));
    let MessageMenuLines { interaction, utility, danger, id } = lines.unwrap_or_default();
    let more_media = media.submenu.map(|items| jsx! { <SubMenu label={tr!("More media actions")} render={move || items.clone()} /> });
    jsx! { <>
        {if selection.is_empty() {
            (can_react || shows_reactions).then(header).unwrap_or_default()
        } else {
            copy_selection()
        }}
        {(!translated.is_empty()).then(|| slots::TRANSLATE_MENU_ITEMS.call(MenuFor { about: translated, on_close: on_close.clone() }))}
        <DataMenuRenderer groups={vec![interaction]} />
        {media.inline.map(|items| jsx! { <MenuGroup>{items}</MenuGroup> })}
        {(media.links.is_some() || more_media.is_some()).then(|| jsx! { <MenuGroup>{media.links}{more_media}</MenuGroup> })}
        <DataMenuRenderer groups={vec![link_url.filter(|_| !from_media).map(|url| link(url)).unwrap_or_default(), utility, danger]} />
        {inline_sticker_items}
        <DataMenuRenderer groups={vec![id]} />
    </> }
}
