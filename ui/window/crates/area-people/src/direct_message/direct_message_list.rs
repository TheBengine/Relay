// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/direct_message/DirectMessageList.tsx (without the phone's list and premium)

use super::dm_list_helpers::get_dm_route_channel_id;
use super::dm_list_item::DMListItem;
use crate::group::{get_create_dm_restriction, CreateDMModal, PersonalNotesContextMenu};
use base::constants::user_constants::relationship_types;
use base::{tr, Id};
use css::{DirectMessageList as styles, MentionBadge as badge_styles};
use host::log::Logger;
use icons::{NotePencilIcon, PlusIcon, UsersThreeIcon};
use shared::confirm_modal::ConfirmModal;
use shared::mention_badge::format_mention_count;
use state::input::keybind_commands::KeybindCommand;
use state::messaging::dm_channel_utils::get_sorted_dm_channels;
use state::messaging::message_commands;
use state::navigation::navigation::NavigationMode;
use state::navigation::{navigation_commands, routes};
use state::slots::{self, RelayRow};
use state::{channels, input_keybind, relationships, runtime_config, users};
use ui::commands::context_menu_commands;
use ui::commands::{modal_commands, toast_commands};
use ui::keybind_hint::{KeybindHint, TooltipWithKeybind};
use shared::confirm_modal::Work;
use ui::{ButtonVariant, Scroller, Trans};
use ui_base::focus_ring::{FocusRing, Offset};
use ui_base::hooks::{use_roving_focus_list, RovingFocus};
use ui_base::state::keyboard_mode;
use ui_base::tooltip::{Tooltip, TooltipPosition};
use view::prelude::*;
use view::LazyText;

const LOGGER: Logger = Logger::new("DMList");

/// features/ui/components/MentionBadge.tsx `MentionBadge`, of its middle size
#[component]
pub fn MentionBadge(mention_count: u32) -> Node {
    if mention_count == 0 {
        return Node::Empty;
    }
    jsx! {
        <div className={cx![badge_styles::badge, badge_styles::badgeMedium]} data-flx="ui.mention-badge.badge">
            {format_mention_count(mention_count)}
        </div>
    }
}

/// How many ask to be friends.
pub fn pending_count() -> u32 {
    let all = relationships().get_relationships();
    all.iter().filter(|with| with.kind == relationship_types::INCOMING_REQUEST).count() as u32
}

#[component]
fn ClickableItem(is_selected: bool, on_click: Callback, on_context_menu: Option<Callback<MouseEvent>>, children: Node) -> Node {
    jsx! {
        <FocusRing offset={Offset::all(-2.0)}>
            <button
                type="button"
                className={if is_selected { styles::clickableItemSelected } else { styles::clickableItem }}
                onClick={move || on_click.run()}
                onContextMenu={move |event: MouseEvent| if let Some(told) = &on_context_menu { told.call(event) }}
                aria-current={is_selected.then_some("page")}
                data-flx="channel.direct-message.dm-list.clickable-item.clickable-item.button"
            >
                {children}
            </button>
        </FocusRing>
    }
}

fn request_purge_personal_notes(notes: Id) {
    let purge = Callback::new(move |_: bool| -> Option<Work> {
        Some(Box::pin(async move {
            match message_commands::purge_personal_notes(notes).await {
                Ok(0) => {
                    toast_commands::brief_success(tr!("Personal notes were already empty"));
                }
                Ok(count) => {
                    toast_commands::brief_success(tr!("Purged {deletedCount, plural, one {# message} other {# messages}} from personal notes", deletedCount = count));
                }
                Err(error) => {
                    LOGGER.error(format!("Failed to purge personal notes: {error}"));
                    modal_commands::push(|| jsx! {
                        <ConfirmModal title={tr!("Couldn't clear personal notes")} description={tr!("Try again in a moment.")} />
                    });
                }
            }
            true
        }))
    });
    modal_commands::push(move || jsx! {
        <ConfirmModal
            title={tr!("Purge personal notes")}
            description={tr!("Are you sure you want to delete every message in your personal notes? This will permanently remove all messages and their attachments. This action cannot be undone.")}
            primaryText={tr!("Purge")}
            primaryVariant={ButtonVariant::Danger}
            onPrimary={purge.clone()}
        />
    });
}

fn select(channel: Option<Id>) {
    navigation_commands::select_channel(Some(Id::ME), channel, None, NavigationMode::Push);
}

fn section_header() -> Node {
    let restricted = get_create_dm_restriction(users().get_current_user().as_deref()).is_some();
    let combo = input_keybind().get_by_action(KeybindCommand::ChatNewDm).combo;
    let hint = if restricted {
        LazyText::Text(tr!("Add an email to message people directly."))
    } else {
        LazyText::Make(Callback::new(move |()| jsx! { <TooltipWithKeybind label={tr!("Create DM")} combo={combo.clone()} /> }))
    };
    let create = move || {
        if !restricted {
            modal_commands::push(|| jsx! { <CreateDMModal /> });
        }
    };
    jsx! {
        <div className={styles::dmSectionHeader} data-flx="channel.direct-message.dm-list.dm-section-header">
            <div className={styles::dmSectionHeaderText} data-flx="channel.direct-message.dm-list.dm-section-header-text">
                <span className={styles::dmSectionHeaderLabel} data-flx="channel.direct-message.dm-list.dm-section-header-label">
                    <Trans>{tr!("Direct messages")}</Trans>
                </span>
            </div>
            {runtime_config().dm_picker_available().then(|| jsx! {
                <Tooltip text={hint} position={TooltipPosition::Top}>
                    <span className={styles::dmCreateButtonTooltipTarget}
                        data-flx="channel.direct-message.direct-message-list.dm-list.dm-create-button-tooltip-target">
                        <FocusRing offset={Offset::all(-2.0)}>
                            <button type="button" className={styles::dmCreateButton} onClick={create} disabled={restricted}
                                aria-label={tr!("Create DM")} data-flx="channel.direct-message.dm-list.dm-create-button.open-create-dm-modal">
                                <PlusIcon weight="bold" className={styles::iconSize4} data-flx="channel.direct-message.dm-list.icon-size4--2" />
                            </button>
                        </FocusRing>
                    </span>
                </Tooltip>
            })}
        </div>
    }
}

fn friends_row(is_selected: bool) -> Node {
    jsx! {
        <ClickableItem isSelected={is_selected} onClick={Callback::new(|()| select(None))}>
            <div className={styles::clickableItemInner} data-flx="channel.direct-message.dm-list.clickable-item-inner">
                <div className={styles::clickableItemContent} data-flx="channel.direct-message.dm-list.clickable-item-content">
                    <div className={styles::clickableItemIcon} data-flx="channel.direct-message.dm-list.clickable-item-icon">
                        <UsersThreeIcon weight="fill" className={styles::iconSize5} data-flx="channel.direct-message.dm-list.icon-size5--4" />
                    </div>
                    <span className={styles::clickableItemText} data-flx="channel.direct-message.dm-list.clickable-item-text">
                        <Trans>{tr!("Friends")}</Trans>
                    </span>
                </div>
                <MentionBadge mentionCount={pending_count()} />
            </div>
        </ClickableItem>
    }
}

fn personal_notes_row(notes: Id, is_selected: bool) -> Node {
    let open_menu = Callback::new(move |event: MouseEvent| {
        event.prevent_default();
        event.stop_propagation();
        let purge = Callback::new(move |()| request_purge_personal_notes(notes));
        let menu = move |on_close: Callback| jsx! { <PersonalNotesContextMenu onPurge={purge.clone()} onClose={on_close} /> };
        context_menu_commands::open_from_event(&event, menu, Default::default());
    });
    jsx! {
        <ClickableItem isSelected={is_selected} onClick={Callback::new(move |()| select(Some(notes)))} onContextMenu={open_menu}>
            <div className={styles::clickableItemContent} data-flx="channel.direct-message.dm-list.clickable-item-content--2">
                <div className={styles::clickableItemIcon} data-flx="channel.direct-message.dm-list.clickable-item-icon--2">
                    <NotePencilIcon weight="fill" className={styles::iconSize5} data-flx="channel.direct-message.dm-list.icon-size5--5" />
                </div>
                <span className={styles::clickableItemText} data-flx="channel.direct-message.dm-list.clickable-item-text--2">
                    {tr!("Personal notes")}
                </span>
            </div>
        </ClickableItem>
    }
}

#[component]
pub fn DMList() -> Node {
    let config = runtime_config();
    let pathname = router::use_location().pathname();
    let own = users().current_user_id();
    let direct_messages_disabled = config.direct_messages_disabled();
    let shown = if direct_messages_disabled { Vec::new() } else { get_sorted_dm_channels(&channels().dm_channels(), own) };
    let list_ref = use_roving_focus_list(RovingFocus {
        enabled: keyboard_mode().enabled(),
        restore_focus_on_window_focus: false,
        ..RovingFocus::new("[data-dm-list-focus-item=\"true\"]")
    });
    let route_channel = get_dm_route_channel_id(&pathname);
    let highlighted = route_channel.filter(|id| Some(*id) != own);
    let notes = own.filter(|_| config.personal_notes_enabled());
    let relay_row = RelayRow {
        item: Callback::new(|(on_click, inside): (Callback, Node)| jsx! { <ClickableItem onClick={on_click}>{inside}</ClickableItem> }),
    };
    let rows = shown.into_iter().map(|channel| {
        let is_selected = highlighted == Some(channel.id);
        jsx! { <DMListItem key={channel.id.to_string()} channel={channel.clone()} isSelected={is_selected} /> }
    });
    let rows: Vec<_> = rows.collect();
    jsx! {
        <div className={styles::dmListContainer} data-flx="channel.direct-message.dm-list.dm-list-container">
            <FocusRing offset={Offset::all(-2.0)}>
                <button type="button" className={styles::dmListHeader} onClick={|| slots::OPEN_QUICK_SWITCHER.call(())}
                    data-flx="channel.direct-message.dm-list.dm-list-header.show.button">
                    <div className={styles::dmListHeaderButton} data-flx="channel.direct-message.dm-list.dm-list-header-button">
                        <span className={styles::dmListHeaderText} data-flx="channel.direct-message.dm-list.dm-list-header-text">
                            <Trans>{tr!("Quick switcher")}</Trans>
                        </span>
                        <div className={styles::dmListHeaderShortcut} data-flx="channel.direct-message.dm-list.dm-list-header-shortcut">
                            <KeybindHint combo={input_keybind().get_by_action(KeybindCommand::NavQuickSwitcher).combo} />
                        </div>
                    </div>
                </button>
            </FocusRing>
            <Scroller key="dm-list-desktop-scroller" className={styles::desktopScroller} data-flx="channel.direct-message.dm-list.desktop-scroller">
                <div className={styles::scrollerContent} data-flx="channel.direct-message.dm-list.scroller-content">
                    <div style={style! { "height" => "var(--spacing-2)" }} data-flx="channel.direct-message.dm-list.div--2" />
                    {(!config.friends_disabled()).then(|| friends_row(pathname == routes::ME))}
                    {slots::RELAY_GROUP_INVITATIONS_ROW.is_filled().then(|| slots::RELAY_GROUP_INVITATIONS_ROW.call(relay_row))}
                    {notes.map(|notes| personal_notes_row(notes, route_channel == own))}
                    {(!direct_messages_disabled).then(|| jsx! {
                        <>
                            <div className={styles::dmSectionSeparator} data-flx="channel.direct-message.dm-list.dm-section-separator" />
                            {section_header()}
                            <div className={styles::dmChannelList} ref={list_ref} data-flx="channel.direct-message.dm-list.dm-channel-list">
                                {rows}
                            </div>
                        </>
                    })}
                    <div className={styles::desktopBottomSpacer} data-flx="channel.direct-message.dm-list.bottom-spacer" />
                </div>
            </Scroller>
        </div>
    }
}
