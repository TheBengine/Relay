// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/direct_message/DMListItem.tsx and useDMListItemHandlers.tsx
// (without the phone's row and its menus)

use crate::group::{leave_group, GroupDMAvatar};
use crate::members::is_member_list_typing;
use base::constants::channel_constants::message_types;
use base::{tr, Id};
use css::DirectMessageList as styles;
use icons::{PushPinIcon, XIcon};
use markdown::{MarkdownContext, MarkdownOptions, SafeMarkdown};
use shared::avatars::ListStatusAwareAvatar;
use shared::use_channel_hover_preload::use_channel_hover_preload;
use shared::use_context_menu_hover_state::use_context_menu_hover_state;
use shared::user_tag::UserTag;
use state::channel::channel_commands::{self, RemoveChannelOptions};
use state::channel::channel_utils::get_dm_display_name;
use state::navigation::navigation::NavigationMode;
use state::navigation::navigation_commands;
use state::slots::{self, CustomStatusShown, MenuFor};
use state::user::nickname_utils::{get_nickname, NameScope};
use state::{messaging_messages, read_states, selected_channel, user_guild_settings, users, Channel, User};
use std::rc::Rc;
use ui::commands::context_menu_commands;
use ui::utils::keyboard_utils::is_keyboard_activation_key;
use ui_base::accessibility::{accessibility, DmMessagePreviewMode};
use ui_base::focus_ring::{FocusRing, Offset};
use ui_base::hooks::{use_text_overflow, TextOverflow};
use ui_base::motion::{self, AnimatePresence, Transition};
use ui_base::state::keyboard_mode;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

#[component]
fn DMListItemNameText(display_name: Str) -> Node {
    let name_ref = use_ref(|| None::<HtmlElement>);
    let measured = TextOverflow { measure_text_range: true, ..Default::default() };
    let is_overflowing = use_text_overflow(name_ref, Some(&display_name), measured);
    let content = jsx! {
        <span ref={name_ref} className={styles::dmItemNameText} data-flx="channel.direct-message.dm-list-item.dm-item-name-text--2">
            {&display_name}
        </span>
    };
    if is_overflowing { jsx! { <Tooltip text={display_name}>{content}</Tooltip> } } else { content }
}

fn is_recipient_typing(channel: &Channel) -> bool {
    channel.recipient_ids.iter().any(|recipient| is_member_list_typing(channel.id, *recipient))
}

/// The newest message under the name, when the settings ask for it. What the system says has no text of its own yet.
fn message_preview(channel: &Channel, has_unread: bool) -> Option<Node> {
    let wanted = match accessibility().dm_message_preview_mode() {
        DmMessagePreviewMode::All => true,
        DmMessagePreviewMode::UnreadOnly => has_unread,
        DmMessagePreviewMode::None => false,
    };
    let message = messaging_messages().get_cached_messages(channel.id).filter(|_| wanted)?.newest()?;
    if !matches!(message.kind, message_types::DEFAULT | message_types::REPLY) {
        return None;
    }
    let name = if Some(message.author.id) == users().current_user_id() {
        tr!("You")
    } else {
        get_nickname(&message.author, NameScope::NoGuild, Some(channel.id))
    };
    let prefix = format!("{} ", tr!("{authorName}:", authorName = name));
    if !message.content.is_empty() {
        let options = MarkdownOptions {
            channel_id: Some(channel.id),
            message_id: Some(message.id),
            disable_animated_emoji: true,
            disable_interactions: true,
            mention_channels: Rc::new(message.mention_channels.to_vec()),
            ..MarkdownOptions::of(MarkdownContext::RestrictedInlineReply)
        };
        return Some(jsx! {
            <>
                {prefix}
                <span className={styles::dmItemPreviewMarkdown} data-flx="channel.direct-message.dm-list-item.get-message-preview.dm-item-preview-markdown">
                    <SafeMarkdown content={message.content.clone()} options={options} />
                </span>
            </>
        });
    }
    (!message.attachments.is_empty()).then(|| jsx! {
        <>
            {prefix}
            <span className={styles::dmItemSubtextItalic} data-flx="channel.direct-message.dm-list-item.get-message-preview.dm-item-subtext-italic">
                {tr!("Sent an attachment")}
            </span>
        </>
    })
}

fn open_menu(event: &MouseEvent, channel: &Rc<Channel>, recipient: &Option<Rc<User>>) {
    event.prevent_default();
    event.stop_propagation();
    let (channel, recipient) = (channel.clone(), recipient.clone());
    let menu = move |on_close: Callback| {
        if channel.is_group_dm() {
            slots::GROUP_DM_CONTEXT_MENU.call(MenuFor { about: channel.clone(), on_close })
        } else {
            slots::DM_CONTEXT_MENU.call(MenuFor { about: (channel.clone(), recipient.clone()), on_close })
        }
    };
    context_menu_commands::open_from_event(event, menu, Default::default());
}

fn remove_channel(channel: &Channel) {
    let id = channel.id;
    if channel.is_group_dm() {
        leave_group(id);
        return;
    }
    wasm_bindgen_futures::spawn_local(async move {
        // It is written down there when this fails, and the conversation comes back.
        let _ = channel_commands::remove(id, false, RemoveChannelOptions::default()).await;
    });
    if rx::untracked(|| selected_channel().selected_channel_ids().get(&Id::ME)) == Some(id) {
        navigation_commands::deselect_guild();
    }
}

#[component]
fn ResolvedDMListItem(channel: Rc<Channel>, is_selected: bool, recipient: Option<Rc<User>>) -> Node {
    let id = channel.id;
    let is_group_dm = channel.is_group_dm();
    let item_ref = use_ref(|| None::<HtmlElement>);
    let is_focused = use_state(|| false);
    let context_menu_open = use_context_menu_hover_state(item_ref, true);
    let preload = use_channel_hover_preload(Some(channel.clone()), None, true);
    let is_muted = user_guild_settings().is_channel_directly_muted(None, id);
    let has_unread = read_states().has_unread(id);
    let mention_count = read_states().get_mention_count(id);
    // getChannelUnreadState
    let shows_unread =
        has_unread && (!is_muted || accessibility().show_faded_unread_on_muted_channels());
    let display_name = get_dm_display_name(&channel);
    use_effect(is_selected, move || {
        if let Some(item) = item_ref.get().filter(|_| is_selected) {
            let options = web::ScrollIntoViewOptions::new();
            options.set_block(web::ScrollLogicalPosition::Nearest);
            item.scroll_into_view_with_scroll_into_view_options(&options);
        }
    });
    let mut parts = vec![display_name.clone()];
    if is_selected {
        parts.push(tr!("selected"));
    }
    if mention_count > 0 {
        parts.push(tr!("{mentionCount, plural, one {# mention} other {# mentions}}", mentionCount = mention_count));
    } else if has_unread {
        parts.push(tr!("unread"));
    }
    if is_muted {
        parts.push(tr!("muted"));
    }
    if channel.is_pinned() {
        parts.push(tr!("pinned"));
    }
    let navigate = use_callback((id, preload.preload_channel_now.clone()), with!((preload) move |()| {
        preload.preload_channel_now.run();
        navigation_commands::select_channel(Some(Id::ME), Some(id), None, NavigationMode::Push);
    }));
    let item_class = if is_selected {
        styles::dmItemSelected
    } else if has_unread {
        styles::dmItemUnread
    } else {
        styles::dmItem
    };
    let is_typing = is_recipient_typing(&channel);
    let avatar = if is_group_dm {
        jsx! { <GroupDMAvatar channel={channel.clone()} size={32} isTyping={is_typing} /> }
    } else {
        jsx! { <ListStatusAwareAvatar user={recipient.clone()} size={32} isTyping={is_typing} showOffline={true} /> }
    };
    let subtext = if is_group_dm {
        jsx! {
            <span className={cx![styles::dmItemSubtext, styles::dmItemMembersSubtext]} data-flx="channel.direct-message.dm-list-item.dm-item--2">
                {tr!("{count, plural, one {# member} other {# members}}", count = channel.recipient_ids.len() + 1)}
            </span>
        }
    } else if let Some(preview) = message_preview(&channel, has_unread) {
        jsx! { <span className={styles::dmItemSubtext} data-flx="channel.direct-message.dm-list-item.dm-item-subtext--2">{preview}</span> }
    } else {
        recipient.as_ref().filter(|_| slots::CUSTOM_STATUS.is_filled()).map_or(Node::Empty, |recipient| {
            slots::CUSTOM_STATUS.call(CustomStatusShown {
                user: recipient.id,
                class_name: Some(styles::dmItemCustomStatus),
                show_tooltip: true,
                constrained: false,
                animate_on_parent_hover: true,
            })
        })
    };
    let bot = recipient.as_ref().filter(|recipient| !is_group_dm && (recipient.bot || recipient.system));
    let still = ui_base::target! { "opacity" => 1, "height" => 8 };
    let close_opacity = (is_focused.get() && keyboard_mode().enabled()).then_some("1");
    let close_label = tr!("Close direct message with {displayName}", displayName = display_name.clone());
    let label = parts.iter().map(|part| &**part).collect::<Vec<_>>().join(", ");
    jsx! {
        <FocusRing offset={Offset::all(-2.0)}>
            <div
                ref={item_ref}
                className={cx![item_class, (is_muted, styles::dmItemMuted), (context_menu_open, styles::contextMenuActive)]}
                onClick={with!((navigate) move || navigate.run())}
                onContextMenu={with!((channel, recipient) move |event: MouseEvent| open_menu(&event, &channel, &recipient))}
                onMouseEnter={with!((preload) move || preload.schedule_channel_preload.run())}
                onMouseLeave={with!((preload) move || preload.cancel_channel_preload.run())}
                onFocus={move || is_focused.set(true)}
                onBlur={move || is_focused.set(false)}
                data-dm-list-focus-item="true"
                role="link"
                tabIndex={0}
                aria-label={label}
                aria-current={is_selected.then_some("page")}
                onKeyDown={move |event: KeyboardEvent| {
                    let is_own = event.target() == Some(event.current_target().into());
                    if is_own && is_keyboard_activation_key(&event.key()) {
                        event.prevent_default();
                        navigate.run();
                    }
                }}
                data-flx="channel.direct-message.dm-list-item.dm-item-selected.navigate-to"
            >
                <AnimatePresence>
                    {shows_unread.then(|| jsx! {
                        <div className={styles::dmItemUnreadIndicatorContainerDesktop}
                            data-flx="channel.direct-message.dm-list-item.dm-item-unread-indicator-container-desktop">
                            <motion::Span
                                initial={still.clone()}
                                animate={still}
                                exit={ui_base::target! { "opacity" => 0 }}
                                transition={Transition::tween(0.0)}
                                className={styles::dmItemUnreadIndicator}
                                data-flx="channel.direct-message.dm-list-item.dm-item-unread-indicator--2"
                            />
                        </div>
                    })}
                </AnimatePresence>
                <div className={styles::dmItemContent} data-flx="channel.direct-message.dm-list-item.dm-item-content--2">
                    <div className={styles::dmItemAvatarWrapper} data-flx="channel.direct-message.dm-list-item.dm-item-avatar-wrapper--2">
                        {avatar}
                    </div>
                    <div className={styles::dmItemInfo} data-flx="channel.direct-message.dm-list-item.dm-item-info--2">
                        <span className={styles::dmItemName} data-flx="channel.direct-message.dm-list-item.dm-item-name--2">
                            {channel.is_pinned().then(|| jsx! {
                                <PushPinIcon weight="fill" className={styles::dmItemPinIcon} data-flx="channel.direct-message.dm-list-item.dm-item-pin-icon--2" />
                            })}
                            <DMListItemNameText displayName={display_name} />
                            {bot.map(|bot| jsx! { <UserTag className={styles::dmItemUserTag} system={bot.system} /> })}
                        </span>
                        {subtext}
                    </div>
                    <FocusRing offset={Offset::all(-2.0)}>
                        <button
                            type="button"
                            tabIndex={-1}
                            className={styles::dmItemCloseButton}
                            style={style! { "opacity" => close_opacity }}
                            onClick={with!((channel) move |event: MouseEvent| {
                                event.prevent_default();
                                event.stop_propagation();
                                remove_channel(&channel);
                            })}
                            aria-label={close_label}
                            data-flx="channel.direct-message.dm-list-item.dm-item-close-button.remove-channel"
                        >
                            <XIcon weight="bold" className={styles::iconSize4} data-flx="channel.direct-message.dm-list-item.icon-size4" />
                        </button>
                    </FocusRing>
                </div>
            </div>
        </FocusRing>
    }
}

#[component]
pub fn DMListItem(channel: Rc<Channel>, is_selected: bool) -> Node {
    let is_group_dm = channel.is_group_dm();
    let recipient = channel.recipient_ids.first().filter(|_| !is_group_dm).and_then(|id| users().get_user(*id));
    if !is_group_dm && recipient.is_none() {
        return Node::Empty;
    }
    jsx! { <ResolvedDMListItem channel={channel} isSelected={is_selected} recipient={recipient} /> }
}
