// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/floating/UserAreaPopout.tsx. Accounts are switched in Relay's own panel.

use super::custom_status_display::CustomStatusDisplay;
use super::custom_status_modal::CustomStatusModal;
use crate::card::profile_card::{ProfileCardContent, ProfileCardFooter, ProfileCardLayout, ProfileCardUserInfo};
use crate::card::profile_card_banner::ProfileCardBanner;
use crate::card::surface_state::{profile_card_display, use_autoplay_expanded_profile_animations};
use crate::card::user_profile_badges::UserProfileBadges;
use crate::card::user_profile_shared::UserProfileBio;
use base::constants::status_constants::status_types::{DND, IDLE, INVISIBLE, ONLINE};
use base::tr;
use css::{UserAreaPopout as styles, UserProfilePopout as profile_styles};
use icons::{CaretRightIcon, ChartLineIcon, CopyIcon, InfoIcon, PencilIcon, SmileyIcon};
use state::app::config::BUILD_VERSION;
use state::app::time_window_presets::{get_time_window_presets, minutes_to_ms, time_window_for_label};
use state::slots;
use state::user::custom_status::normalize_custom_status;
use state::user::nickname_utils::{get_nickname, NameScope};
use state::user::profile_display_utils::ProfileDisplayContext;
use state::user::profile_edit_access::{can_edit_own_profile_badges, can_open_profile_editor};
use state::user::profile_utils::{create_mock_profile, MockProfile};
use state::user::user_profile_commands::open_user_profile;
use state::{own_profile_badges, presence, status_expiry, user_profile, user_settings, users};
use std::rc::Rc;
use ui::button::{Button, ButtonVariant};
use ui::commands::modal_commands::{self, modal};
use ui::commands::text_copy_commands;
use ui::components::StatusIndicator;
use ui::utils::status_types::status_type_label;
use ui::{Tooltip, Trans};
use ui_base::floating::Placement;
use ui_base::focus_ring::{FocusRing, FocusRingScope};
use ui_base::popover::{Popout, PopoutAnimation, PopoutRender};
use ui_base::state::popouts;
use ui_base::theme::rem_from_px;
use view::prelude::*;

const FLX: &str = "app.floating.user-area-popout";

fn close_popouts() {
    popouts().close_all();
}
fn copy(text: Str) {
    view::spawn(async move {
        text_copy_commands::copy(&text, false).await;
    });
}

fn choose_status(status: &'static str, duration_ms: Option<f64>, on_close: &Callback) {
    status_expiry().set_active_status_expiry(status.into(), duration_ms, None);
    on_close.run();
    close_popouts();
}

fn expiry_options(status: &'static str, on_close: Callback, close_expiry: Callback) -> Node {
    let options = get_time_window_presets(false, true).into_iter().map(|preset| {
        let duration = minutes_to_ms(preset.minutes);
        let choose = with!((on_close, close_expiry) move || {
            choose_status(status, duration, &on_close);
            close_expiry.run();
        });
        jsx! {
            <FocusRing key={preset.key.as_str()} offset={-2}>
                <button type="button" className={styles::expiryItem} onClick={choose}
                    data-flx={format!("{FLX}.status-menu.expiry-item.select.button")}>
                    <span className={styles::expiryLabel} data-flx={format!("{FLX}.status-menu.expiry-label")}>
                        {time_window_for_label(preset.key).unwrap_or_else(|| tr!("Until I change it"))}
                    </span>
                </button>
            </FocusRing>
        }
    });
    let options: Vec<Node> = options.collect();
    jsx! { <div className={styles::expiryPopup} data-flx={format!("{FLX}.status-menu.expiry-popup")}>{options}</div> }
}

#[component]
fn StatusMenu(on_close: Callback) -> Node {
    let row = |status: &'static str| {
        let has_expiry = status != ONLINE;
        let description = match status {
            DND => Some("You won't receive notifications on desktop"),
            INVISIBLE => Some("You'll appear offline"),
            _ => None,
        };
        let flx = |part: &str| format!("{FLX}.status-menu.{part}");
        let content = jsx! {
            <FocusRing offset={-2}>
                <button type="button" className={styles::statusMenuItem} onClick={with!((on_close) move || choose_status(status, None, &on_close))}
                    data-flx={flx("status-menu-item.select.button")}>
                    <div className={styles::statusMenuIcon} data-flx={flx("status-menu-icon")}>
                        <StatusIndicator status={status} size={14.0} monochromeColor="var(--brand-primary-fill)" />
                    </div>
                    <div className={styles::statusMenuText} data-flx={flx("status-menu-text")}>
                        <span className={styles::statusMenuLabel} data-flx={flx("status-menu-label")}>{status_type_label(status)}</span>
                        {description.map(|description| jsx! {
                            <span className={styles::statusMenuDescription} data-flx={flx("status-menu-description")}>
                                <Trans>{description}</Trans>
                            </span>
                        })}
                    </div>
                    {has_expiry.then(|| jsx! {
                        <CaretRightIcon size={14} weight="bold" className={cx![css::DirectionalIcons::mirrored, styles::statusMenuChevron]} data-flx={flx("status-menu-chevron")} />
                    })}
                </button>
            </FocusRing>
        };
        if !has_expiry {
            return jsx! { <div key={status} className={styles::statusMenuRow} data-flx={flx("status-menu-row")}>{content}</div> };
        }
        let expiry = with!((on_close) move |render: PopoutRender| expiry_options(status, on_close.clone(), render.on_close));
        jsx! {
            <Popout key={status} hoverDelay={200} position={Placement::RIGHT_START} offsetMainAxis={8.0} animationType={PopoutAnimation::None}
                render={expiry}>
                {content}
            </Popout>
        }
    };
    jsx! {
        <div className={styles::statusMenu} data-flx={format!("{FLX}.status-menu.status-menu")}>
            {[ONLINE, IDLE, DND, INVISIBLE].map(row).to_vec()}
        </div>
    }
}

/// `rest`: the `data-flx`, and what a popout around it adds.
#[component]
fn ActionButton(icon: Node, label: Str, hint: Option<&'static str>, chevron: bool, #[rest] rest: Attrs) -> Node {
    let flx = |part: &str| format!("{FLX}.action-button.{part}");
    jsx! {
        <FocusRing offset={-2}>
            <button type="button" className={styles::actionButton} {..rest}>
                <div className={styles::actionIcon} aria-hidden="true" data-flx={flx("action-icon")}>{icon}</div>
                <div className={styles::actionContent} data-flx={flx("action-content")}>
                    <span className={styles::actionLabel} data-flx={flx("action-label")}>{label}</span>
                    {hint.map(|hint| jsx! {
                        <span className={styles::actionHint} data-flx={flx("action-hint")}><Trans>{hint}</Trans></span>
                    })}
                </div>
                {chevron.then(|| jsx! {
                    <CaretRightIcon size={14} weight="bold" className={cx![css::DirectionalIcons::mirrored, styles::actionChevron]} aria-hidden="true" data-flx={flx("action-chevron")} />
                })}
            </button>
        </FocusRing>
    }
}

fn developer_actions() -> Node {
    let divider = |number: &str| jsx! { <div className={styles::actionDivider} data-flx={format!("{FLX}.action-divider{number}")} /> };
    let info = jsx! { <InfoIcon size={rem_from_px(16)} weight="bold" data-flx={format!("{FLX}.info-icon")} /> };
    let chart = jsx! { <ChartLineIcon size={rem_from_px(16)} weight="bold" data-flx={format!("{FLX}.chart-line-icon")} /> };
    let in_call = slots::VOICE_CONNECTION.call(()).connected;
    jsx! {
        <>
            {divider("--3")}
            <ActionButton icon={info} label={tr!("Copy build info")}
                onClick={|| copy(host::client_info::build_line("stable", BUILD_VERSION, "en-GB").into())}
                data-flx={format!("{FLX}.action-button.copy-build-info")} />
            {divider("--4")}
            <ActionButton icon={chart} label={tr!("Copy voice diagnostics")} hint={in_call.then_some("In a call")}
                onClick={|| slots::COPY_VOICE_DIAGNOSTICS.call(())} data-flx={format!("{FLX}.action-button.copy-voice-diagnostics")} />
        </>
    }
}

#[component]
pub fn UserAreaPopout() -> Node {
    let container = use_ref(|| None::<HtmlElement>);
    let always_animate = use_autoplay_expanded_profile_animations();
    let Some(user) = users().current_user() else { return Node::Empty };
    let user_id = user.id;
    let status = presence().get_status(user_id);
    let profile = user_profile().get_profile(user_id, None).unwrap_or_else(|| {
        let badges = own_profile_badges().value_for(Some(user_id)).map(|value| value.profile_badges.to_vec()).unwrap_or_default();
        Rc::new(create_mock_profile(&user, MockProfile { profile_badges: badges, ..Default::default() }))
    });
    let context = ProfileDisplayContext {
        user: user.clone(),
        profile: Some(profile.clone()),
        guild_id: None,
        guild_member: None,
        guild_member_profile: None,
    };
    let display = profile_card_display(&context, &Default::default(), None, None);
    let custom_status = presence().get_custom_status(user_id);
    let open_profile = Callback::new(move |()| {
        open_user_profile(user_id, None, false);
        close_popouts();
    });
    let open_settings = || {
        slots::OPEN_USER_SETTINGS.call(Some("my_profile"));
        close_popouts();
    };
    let edit_badges = can_edit_own_profile_badges(user_id, Some(&profile)).then(|| Callback::new(|()| {
        slots::OPEN_USER_SETTINGS_SECTION.call(("my_profile", "profile-badges".into()));
        close_popouts();
    }));
    let open_status = Callback::new(|()| {
        modal_commands::push(modal(|| jsx! { <CustomStatusModal /> }));
        close_popouts();
    });
    let tag = user.tag();
    let copy_name = jsx! {
        <Tooltip text={tr!("Copy username")}>
            <FocusRing offset={-2}>
                <button type="button" className={styles::copyUsernameButton} onClick={move || copy(tag.clone())} aria-label={tr!("Copy username")}
                    data-flx={format!("{FLX}.copy-username-button.copy-user-tag")}>
                    <CopyIcon size={rem_from_px(14)} weight="fill" data-flx={format!("{FLX}.copy-icon")} />
                </button>
            </FocusRing>
        </Tooltip>
    };
    let status_row = if normalize_custom_status(custom_status.as_ref()).is_some() {
        jsx! {
            <CustomStatusDisplay customStatus={Some(custom_status)} className={profile_styles::profileCustomStatusText} allowJumboEmoji
                maxLines={0} onEdit={open_status} alwaysAnimate={always_animate} />
        }
    } else {
        jsx! {
            <FocusRing offset={-2}>
                <button type="button" className={styles::customStatusPlaceholder} onClick={open_status}
                    data-flx={format!("{FLX}.custom-status-placeholder.open-custom-status.button")}>
                    <SmileyIcon size={rem_from_px(14)} weight="regular" className={styles::customStatusPlaceholderIcon}
                        data-flx={format!("{FLX}.custom-status-placeholder-icon")} />
                    <span className={styles::customStatusPlaceholderText} data-flx={format!("{FLX}.custom-status-placeholder-text")}>
                        <Trans>"Set a custom status"</Trans>
                    </span>
                </button>
            </FocusRing>
        }
    };
    let pronouns = display.profile_data.as_ref().and_then(|data| data.pronouns.clone());
    let pencil = jsx! { <PencilIcon size={rem_from_px(16)} weight="bold" data-flx={format!("{FLX}.pencil-icon")} /> };
    let status_icon = jsx! { <StatusIndicator status={&status} size={14.0} /> };
    jsx! {
        <FocusRingScope containerRef={container}>
            <div ref={container} className={styles::container} data-flx={format!("{FLX}.container")}>
                <ProfileCardLayout borderColor={&display.accent_color} className={profile_styles::profilePopoutCard}>
                    <ProfileCardBanner banner={display.banner} bannerColor={display.accent_color} user={&user} avatar={display.avatar}
                        onAvatarClick={open_profile.clone()} />
                    <UserProfileBadges badges={profile.profile_badges.clone()} onEditBadges={edit_badges}
                        data-flx={format!("{FLX}.user-profile-badges")} />
                    <ProfileCardContent>
                        <ProfileCardUserInfo displayName={get_nickname(&user, NameScope::default(), None)} user={&user} pronouns={pronouns}
                            isClickable={false} usernameActions={copy_name} />
                        <div className={styles::customStatusRow} data-flx={format!("{FLX}.custom-status-row")}>{status_row}</div>
                        <UserProfileBio profile={&profile} onShowMore={open_profile} />
                    </ProfileCardContent>
                    <ProfileCardFooter>
                        <div className={styles::footer} data-flx={format!("{FLX}.footer")}>
                            <div className={styles::actionGroup} data-flx={format!("{FLX}.action-group")}>
                                <Popout hoverDelay={0} hoverCloseDelay={120} position={Placement::RIGHT_START} offsetMainAxis={8.0}
                                    animationType={PopoutAnimation::None}
                                    render={|render: PopoutRender| jsx! { <StatusMenu onClose={render.on_close} /> }}>
                                    <ActionButton icon={status_icon} label={status_type_label(&status)} chevron
                                        data-flx={format!("{FLX}.action-button")} />
                                </Popout>
                                <div className={styles::actionDivider} data-flx={format!("{FLX}.action-divider")} />
                                {user_settings().developer_mode().then(developer_actions)}
                            </div>
                            {can_open_profile_editor(Some(&user)).then(|| jsx! {
                                <Button variant={ButtonVariant::Primary} fitContainer leftIcon={pencil} onClick={open_settings}
                                    className={styles::editProfileButton} data-flx={format!("{FLX}.edit-profile-button.open-edit-profile")}>
                                    <Trans>"Edit profile"</Trans>
                                </Button>
                            })}
                        </div>
                    </ProfileCardFooter>
                </ProfileCardLayout>
            </div>
        </FocusRingScope>
    }
}
