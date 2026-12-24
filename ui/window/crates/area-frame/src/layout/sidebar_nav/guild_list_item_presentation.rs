// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/sidebar_nav/GuildListItemPresentation.tsx

use shared::avatars::GuildAcronym;
use super::use_guild_list_item_drag_and_drop::GuildListItemDragAndDrop;
use super::voice_badge::{VoiceBadge, VoiceBadgeActivity};
use crate::stores::rail_items::{
    guild_rail_icon_url, LongPressable, MentionBadgeAnimated, FLX,
};
use crate::layout::dnd::guild_reorder_state_machine::GuildReorderIndicator;
use base::constants::guild_constants::guild_features;
use css::GuildsLayout as styles;
use icons::{ExclamationMarkIcon, PauseIcon};
use state::{guilds, Guild};
use std::rc::Rc;
use ui_base::accessibility::accessibility;
use ui_base::motion::{AnimePresence, AnimeSpan, Ease, Target, Transition};
use view::prelude::*;

ui_base::anime_element! { ItemIcon "flx-app-guild-list-item-icon" }

#[component]
fn GuildListItemBadges(
    guild: Rc<Guild>,
    mention_count: u32,
    can_manage_guild: bool,
    has_voice_activity: bool,
    voice_badge_activity: Option<VoiceBadgeActivity>,
) -> Node {
    let has_paused_invites = can_manage_guild
        && guild.has_feature(guild_features::INVITES_DISABLED)
        && mention_count == 0
        && !has_voice_activity;
    jsx! {
        <>
            {(!guild.unavailable).then(|| jsx! {
                <flx-app-guild-list-item-badge
                    className={cx![FLX, styles::guildBadge, (mention_count > 0, styles::guildBadgeActive)]}
                    data-flx="app.sidebar-nav.guild-list-item-presentation.guild-list-item-badges.guild-badge"
                >
                    <MentionBadgeAnimated mentionCount={mention_count} size="small" />
                </flx-app-guild-list-item-badge>
            })}
            {voice_badge_activity.map(|activity| jsx! { <VoiceBadge activity={activity} /> })}
            {has_paused_invites.then(|| jsx! {
                <flx-app-guild-list-item-invites-badge
                    className={cx![FLX, styles::guildInvitesPausedBadge]}
                    data-flx="app.sidebar-nav.guild-list-item-presentation.guild-list-item-badges.guild-invites-paused-badge"
                >
                    <flx-app-guild-list-item-invites-icon
                        className={cx![FLX, styles::guildInvitesPausedBadgeInner]}
                        data-flx="app.sidebar-nav.guild-list-item-presentation.guild-list-item-badges.guild-invites-paused-badge-inner"
                    >
                        <PauseIcon
                            weight="fill"
                            className={styles::guildInvitesPausedIcon}
                            data-flx="app.sidebar-nav.guild-list-item-presentation.guild-list-item-badges.guild-invites-paused-icon"
                        />
                    </flx-app-guild-list-item-invites-icon>
                </flx-app-guild-list-item-invites-badge>
            })}
            {guild.unavailable.then(|| jsx! {
                <flx-app-guild-list-item-error-badge
                    className={cx![FLX, styles::guildErrorBadge]}
                    data-flx="app.sidebar-nav.guild-list-item-presentation.guild-list-item-badges.guild-error-badge"
                >
                    <flx-app-guild-list-item-error-icon
                        className={cx![FLX, styles::guildErrorBadgeInner]}
                        data-flx="app.sidebar-nav.guild-list-item-presentation.guild-list-item-badges.guild-error-badge-inner"
                    >
                        <ExclamationMarkIcon
                            weight="regular"
                            className={styles::guildErrorIcon}
                            data-flx="app.sidebar-nav.guild-list-item-presentation.guild-list-item-badges.guild-error-icon"
                        />
                    </flx-app-guild-list-item-error-icon>
                </flx-app-guild-list-item-error-badge>
            })}
        </>
    }
}

fn combine_preview_icon(guild: &Guild) -> Node {
    let url = guild_rail_icon_url(guild, false);
    let has_no_icon = url.is_empty();
    jsx! {
        <flx-app-combine-preview-icon
            key={guild.id}
            className={cx![FLX, styles::combinePreviewIcon, (has_no_icon, styles::combinePreviewIconInitials)]}
            style={style! { "background-image" => (!has_no_icon).then(|| format!("url({url})")) }}
            data-flx="app.sidebar-nav.guild-list-item-presentation.combine-preview-icon.combine-preview-icon"
        >
            {has_no_icon.then(|| jsx! {
                <GuildAcronym name={&guild.name}
                    dataFlx={Some("app.sidebar-nav.guild-list-item-presentation.combine-preview-icon.acronym".into())} />
            })}
        </flx-app-combine-preview-icon>
    }
}

/// The folder that would come of it: this community and the dragged one.
#[component]
fn CombinePreview(target_guild: Rc<Guild>, source_guild_id: Str) -> Node {
    // The source stops the window when the dragged community is gone; here its place stays empty.
    let source_guild = source_guild_id.parse().ok().and_then(|id| guilds().get_guild(id));
    jsx! {
        <flx-app-combine-preview
            className={cx![FLX, styles::combinePreview]}
            data-flx="app.sidebar-nav.guild-list-item-presentation.combine-preview.combine-preview"
        >
            <flx-app-combine-preview-grid
                className={cx![FLX, styles::combinePreviewGrid]}
                data-flx="app.sidebar-nav.guild-list-item-presentation.combine-preview.combine-preview-grid"
            >
                {combine_preview_icon(&target_guild)}
                {source_guild.map(|guild| combine_preview_icon(&guild))}
                <flx-app-combine-preview-icon
                    className={cx![FLX, styles::combinePreviewIcon, styles::combinePreviewIconEmpty]}
                    data-flx="app.sidebar-nav.guild-list-item-presentation.combine-preview.combine-preview-icon--2"
                />
                <flx-app-combine-preview-icon
                    className={cx![FLX, styles::combinePreviewIcon, styles::combinePreviewIconEmpty]}
                    data-flx="app.sidebar-nav.guild-list-item-presentation.combine-preview.combine-preview-icon--3"
                />
            </flx-app-combine-preview-grid>
        </flx-app-combine-preview>
    }
}

/// The refs of the row come with `rest`.
#[component]
pub fn GuildListItemPresentation(
    guild: Rc<Guild>,
    is_sorting_list: bool,
    is_selected: bool,
    context_menu_open: bool,
    show_guild_indicator: bool,
    indicator_target: Target,
    background_image: Option<Str>,
    icon_border_radius: &'static str,
    mention_count: u32,
    can_manage_guild: bool,
    has_voice_activity: bool,
    voice_badge_activity: Option<VoiceBadgeActivity>,
    guild_aria_label: Str,
    focus_ring_target_ref: Ref<Option<HtmlElement>>,
    drag_and_drop: GuildListItemDragAndDrop,
    on_click: Callback,
    on_context_menu: Callback<MouseEvent>,
    on_key_down: Callback<KeyboardEvent>,
    #[rest] rest: Attrs,
) -> Node {
    use GuildReorderIndicator as Shown;
    let drop_indicator = drag_and_drop.drop_indicator;
    let reduced = accessibility().use_reduced_motion();
    let indicator_leave = ui_base::target! { "opacity" => if reduced { 1 } else { 0 } };
    let indicator_tween = Transition::tween(if reduced { 0.0 } else { 0.2 }).ease([0.25, 0.1, 0.25, 1.0]);
    let icon_tween = Transition::tween(if reduced { 0.0 } else { 0.07 }).ease(Ease::EaseOut);
    let has_painted_icon = background_image.is_some();
    let combine_source =
        drag_and_drop.combine_source_guild_id.filter(|_| drop_indicator == Some(Shown::Combine));
    jsx! {
        <LongPressable
            {..rest}
            className={cx![
                styles::guildListItem,
                styles::guildListReorderTarget,
                (context_menu_open, styles::contextMenuHover),
                (drop_indicator == Some(Shown::Top), styles::dropIndicatorTop),
                (drop_indicator == Some(Shown::Bottom), styles::dropIndicatorBottom),
                (drop_indicator == Some(Shown::Combine), styles::dropIndicatorCombine),
            ]}
            aria-label={guild_aria_label}
            onClick={move || on_click.run()}
            onContextMenu={on_context_menu}
            onKeyDown={on_key_down}
            role="button"
            tabIndex={0}
            data-guild-list-focus-item="true"
            data-guild-id={guild.id.to_string()}
            onLongPress={|| ()}
            data-flx="app.sidebar-nav.guild-list-item-presentation.guild-list-item.click"
            aria-current={is_selected.then_some("page")}
        >
            <AnimePresence>
                {(!is_sorting_list && show_guild_indicator).then(|| jsx! {
                    <flx-app-guild-list-item-indicator
                        className={cx![FLX, styles::guildIndicator]}
                        data-flx="app.sidebar-nav.guild-list-item-presentation.guild-indicator"
                    >
                        <AnimeSpan
                            className={styles::guildIndicatorBar}
                            from={false}
                            to={indicator_target}
                            leave={indicator_leave}
                            tween={indicator_tween}
                            data-flx="app.sidebar-nav.guild-list-item-presentation.guild-indicator-bar"
                        />
                    </flx-app-guild-list-item-indicator>
                })}
            </AnimePresence>
            <flx-app-guild-list-item-frame
                className={cx![FLX, styles::relative]}
                data-flx="app.sidebar-nav.guild-list-item-presentation.relative"
            >
                <ItemIcon
                    ref={focus_ring_target_ref}
                    tabIndex={-1}
                    className={cx![
                        styles::guildIcon,
                        (!has_painted_icon, styles::guildIconNoImage),
                        (is_selected, styles::guildIconSelected),
                    ]}
                    to={ui_base::target! { "border-radius" => icon_border_radius }}
                    from={false}
                    tween={icon_tween}
                    style={style! {
                        "background-image" => background_image,
                        "cursor" => drag_and_drop.is_dragging.then_some("grabbing"),
                    }}
                    data-flx="app.sidebar-nav.guild-list-item-presentation.guild-icon"
                >
                    {(!has_painted_icon).then(|| jsx! {
                        <GuildAcronym name={&guild.name}
                            dataFlx={Some("app.sidebar-nav.guild-list-item-presentation.guild-icon-acronym".into())} />
                    })}
                </ItemIcon>
                <GuildListItemBadges
                    guild={&guild}
                    mentionCount={mention_count}
                    canManageGuild={can_manage_guild}
                    hasVoiceActivity={has_voice_activity}
                    voiceBadgeActivity={voice_badge_activity}
                />
            </flx-app-guild-list-item-frame>
            {combine_source.map(|source| jsx! { <CombinePreview targetGuild={&guild} sourceGuildId={source} /> })}
        </LongPressable>
    }
}
