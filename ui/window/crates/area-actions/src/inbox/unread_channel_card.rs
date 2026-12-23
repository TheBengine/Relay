// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/floating/UnreadChannelsContent.tsx

use super::channel_source_preview::get_channel_display_name;
use super::unread_channel_previews::ChannelPreviewData;
use super::{jump_to_message, InboxMessageHeader};
use base::{tr, Id};
use css::{MessagePreview as preview_styles, UnreadChannelsContent as styles};
use icons::{BellIcon, BellSlashIcon, CaretDownIcon, CheckIcon, Icon, Weight};
use state::messaging::message_commands::ensure_members_for_messages;
use state::read_state::read_state_commands::ack;
use state::slots::{self, MenuFor, MessageStreamPreview};
use state::{unread_channels, user_guild_settings, Channel, Message};
use std::rc::Rc;
use ui::commands::context_menu_commands::open_from_element_bottom_right;
use ui::components::spinner::Spinner;
use ui::FocusRing;
use ui_base::accessibility::accessibility;
use ui_base::motion::{self, AnimatePresence, Ease, Initial, Transition};
use ui_base::target;
use ui_base::tooltip::{Tooltip, TooltipPosition};
use view::prelude::*;

fn collapse_button(channel_id: Id, heading: &Str, is_collapsed: bool) -> Node {
    let label = if is_collapsed {
        tr!("Expand unread messages for {channel_heading}", channel_heading = heading)
    } else {
        tr!("Collapse unread messages for {channel_heading}", channel_heading = heading)
    };
    jsx! {
        <Tooltip text={if is_collapsed { tr!("Expand") } else { tr!("Collapse") }} position={TooltipPosition::Top}
            data-flx="app.floating.unread-channels-content.unread-channel-card.tooltip">
            <FocusRing offset={-2} data-flx="app.floating.unread-channels-content.unread-channel-card.focus-ring--2">
                <button type="button" className={cx![styles::collapseButton, (is_collapsed, styles::collapseButtonCollapsed)]}
                    onClick={move || unread_channels().toggle_collapsed(channel_id)} aria-label={label} aria-expanded={!is_collapsed}
                    data-flx="app.floating.unread-channels-content.unread-channel-card.collapse-button.toggle-collapse">
                    <CaretDownIcon className={styles::collapseIcon} weight={Weight::Bold}
                        data-flx="app.floating.unread-channels-content.unread-channel-card.collapse-icon" />
                </button>
            </FocusRing>
        </Tooltip>
    }
}

fn header_actions(channel: Rc<Channel>) -> Node {
    let channel_id = channel.id;
    let is_muted = user_guild_settings().is_muted_at_any_level(channel.guild_id, channel_id);
    let bell = if is_muted { BellSlashIcon::ICON } else { BellIcon::ICON };
    let open_notification_settings = with!((channel) move |event: MouseEvent| {
        let menu = with!((channel) move |on_close: Callback| {
            slots::CHANNEL_NOTIFICATION_SETTINGS.call(MenuFor { about: channel.clone(), on_close })
        });
        open_from_element_bottom_right(&event, menu, Default::default());
    });
    jsx! {
        <>
            <Tooltip text={tr!("Notification settings")} position={TooltipPosition::Top}
                data-flx="app.floating.unread-channels-content.unread-channel-card.tooltip--2">
                <FocusRing offset={-2} data-flx="app.floating.unread-channels-content.unread-channel-card.focus-ring--3">
                    <button type="button" className={styles::headerIconButton} onClick={open_notification_settings}
                        aria-label={tr!("Notification settings")}
                        data-flx="app.floating.unread-channels-content.unread-channel-card.header-icon-button.open-notification-settings">
                        <Icon icon={bell} className={styles::headerIcon} weight={Weight::Fill}
                            data-flx="app.floating.unread-channels-content.unread-channel-card.header-icon" />
                    </button>
                </FocusRing>
            </Tooltip>
            <Tooltip text={tr!("Mark as read")} position={TooltipPosition::Top}
                data-flx="app.floating.unread-channels-content.unread-channel-card.tooltip--3">
                <FocusRing offset={-2} data-flx="app.floating.unread-channels-content.unread-channel-card.focus-ring--4">
                    <button type="button" className={styles::headerIconButton} onClick={move || ack(channel_id, true, false)}
                        aria-label={tr!("Mark as read")}
                        data-flx="app.floating.unread-channels-content.unread-channel-card.header-icon-button.mark-as-read">
                        <CheckIcon className={styles::headerIcon} weight={Weight::Bold}
                            data-flx="app.floating.unread-channels-content.unread-channel-card.header-icon--2" />
                    </button>
                </FocusRing>
            </Tooltip>
        </>
    }
}

fn jump_button(channel_id: Id, message: &Message) -> Node {
    let message_id = message.id;
    jsx! {
        <FocusRing offset={-2} data-flx="app.floating.unread-channels-content.render-message-actions.focus-ring">
            <button type="button" className={cx![preview_styles::actionButton, styles::jumpButton]}
                onClick={move || jump_to_message(channel_id, message_id)}
                data-flx="app.floating.unread-channels-content.render-message-actions.jump-button.jump-to-message">
                {tr!("Jump")}
            </button>
        </FocusRing>
    }
}

/// `preview_data`: nothing while it is on its way.
#[component]
pub fn UnreadChannelCard(
    channel: Rc<Channel>,
    heading_id: Str,
    preview_data: Option<ChannelPreviewData>,
    mention_count: u32,
    unread_count: u32,
) -> Node {
    let channel_id = channel.id;
    let is_collapsed = unread_channels().is_collapsed(channel_id);
    let is_loading = preview_data.is_none();
    let ChannelPreviewData { messages, oldest_unread_message_id } = preview_data.unwrap_or_default();
    let has_more_unread_than_shown = oldest_unread_message_id.is_some() && unread_count as usize > messages.len();
    let ids: Vec<Id> = messages.iter().map(|message| message.id).collect();
    use_effect(ids, with!((messages) move || {
        if !messages.is_empty() {
            view::spawn(async move { ensure_members_for_messages(&messages).await });
        }
    }));
    let header_click = Callback::new(move |()| {
        if let Some(oldest) = oldest_unread_message_id {
            jump_to_message(channel_id, oldest);
        }
    });
    let stream = (!messages.is_empty()).then(|| {
        slots::MESSAGE_STREAM_PREVIEW.call(MessageStreamPreview {
            channel: channel.clone(),
            messages: messages.clone(),
            oldest_unread_message_id,
            message_row_class_name: styles::messageRow.into(),
            message_actions_class_name: styles::messageActions.into(),
            date_divider_class_name: styles::previewDateDivider.into(),
            render_message_actions: Callback::new(move |message: Rc<Message>| jump_button(channel_id, &message)),
            on_heading_activate: Callback::new(move |message_id| jump_to_message(channel_id, message_id)),
        })
    });
    let heading = get_channel_display_name(&channel);
    let heading_text = if mention_count > 0 {
        tr!(
            "{channel_heading}, {mention_count, plural, one {# mention} other {# mentions}}",
            channel_heading = &heading,
            mention_count = mention_count
        )
    } else {
        heading.clone()
    };
    let seconds = if accessibility().use_reduced_motion() { 0.0 } else { 0.22 };
    let closed = target! { "height" => 0, "opacity" => 0 };
    let open = target! { "height" => "auto", "opacity" => 1 };
    let preview = (!is_collapsed).then(|| jsx! {
        <motion::Div key="preview" className={styles::collapseContainer} initial={Initial::from(closed.clone())} animate={open}
            exit={closed} transition={Transition::tween(seconds).ease(Ease::Bezier(0.4, 0.0, 0.2, 1.0))}
            data-flx="app.floating.unread-channels-content.unread-channel-card.collapse-container">
            <div className={preview_styles::previewCard} data-flx="app.floating.unread-channels-content.unread-channel-card.div">
                {if is_loading {
                    jsx! {
                        <div className={styles::cardPlaceholder}
                            data-flx="app.floating.unread-channels-content.unread-channel-card.card-placeholder">
                            <Spinner />
                        </div>
                    }
                } else {
                    jsx! {
                        <div className={styles::messageStream}
                            data-flx="app.floating.unread-channels-content.unread-channel-card.message-stream">
                            {stream}
                        </div>
                    }
                }}
                {has_more_unread_than_shown.then(|| jsx! {
                    <div className={styles::previewFooter}
                        data-flx="app.floating.unread-channels-content.unread-channel-card.preview-footer">
                        <FocusRing offset={-2} data-flx="app.floating.unread-channels-content.unread-channel-card.focus-ring--5">
                            <button type="button" className={styles::viewAllButton} onClick={with!((header_click) move || header_click.run())}
                                data-flx="app.floating.unread-channels-content.unread-channel-card.view-all-button.header-click">
                                {tr!("View all unread")}
                            </button>
                        </FocusRing>
                    </div>
                })}
            </div>
        </motion::Div>
    });
    jsx! {
        <FocusRing offset={2} data-flx="app.floating.unread-channels-content.unread-channel-card.focus-ring">
            <section className={styles::channelCard} aria-labelledby={heading_id.clone()} data-inbox-channel-section="" tabIndex={-1}
                data-flx="app.floating.unread-channels-content.unread-channel-card.channel-card">
                <h2 id={heading_id} className={styles::srOnly}
                    data-flx="app.floating.unread-channels-content.unread-channel-card.sr-only">
                    <button type="button" tabIndex={-1} className={styles::channelHeadingButton}
                        onClick={with!((header_click) move || header_click.run())} disabled={oldest_unread_message_id.is_none()}
                        data-flx="app.floating.unread-channels-content.unread-channel-card.channel-heading-button.header-click">
                        {heading_text}
                    </button>
                </h2>
                <InboxMessageHeader channel={&channel} className={styles::stickyChannelHeader} onClick={header_click}
                    mentionCount={mention_count} leftAdornment={collapse_button(channel_id, &heading, is_collapsed)}
                    rightActions={header_actions(channel.clone())} />
                <AnimatePresence initial={false}>{preview}</AnimatePresence>
            </section>
        </FocusRing>
    }
}
