// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/profile/profile_card/: ProfileCardActions.tsx, ProfileCardContent.tsx,
// ProfileCardFooter.tsx, ProfileCardLayout.tsx and ProfileCardUserInfo.tsx

use base::{tr, Id};
use css::{ProfileCardContent as content, ProfileCardFooter as footer, ProfileCardLayout as layout, ProfileCardUserInfo as info};
use icons::ListPlusIcon;
use shared::user_tag::UserTag;
use state::streamer_mode;
use state::user::nickname_utils::format_tag_for_streamer_mode;
use state::{user_note, User};
use std::rc::Rc;
use ui::{Tooltip, TooltipMaxWidth, Trans};
use ui_base::focus_ring::FocusRing;
use ui_base::hooks::{use_text_overflow, TextOverflow};
use view::prelude::*;
use view::LazyText;

/// The button for one's note about the person; the one for the id is not there in Relay.
#[component]
pub fn ProfileCardActions(user_id: Id, is_hovering: bool, on_note_click: Callback) -> Node {
    use css::ProfileCardActions as styles;
    let note = user_note().get_user_note(user_id);
    let button = use_ref(|| None::<HtmlElement>);
    if streamer_mode().should_hide_personal_information() {
        return Node::Empty;
    }
    let has_note = !note.is_empty();
    let tip = if has_note {
        LazyText::Make(Callback::new(move |()| jsx! {
            <div className={styles::noteTooltipContent} data-flx="user.profile.profile-card.profile-card-actions.note-tooltip-content">
                {&note}
            </div>
        }))
    } else {
        LazyText::Text(tr!("Add note"))
    };
    jsx! {
        <div className={cx![styles::noteButtonContainer, (is_hovering, styles::noteButtonContainerVisible)]}
            data-flx="user.profile.profile-card.profile-card-actions.note-button-container">
            <FocusRing offset={-2} focusTarget={button} ringTarget={button}>
                <Tooltip text={tip} maxWidth={TooltipMaxWidth::None}>
                    <button ref={button} type="button" onClick={on_note_click} className={styles::noteButton}
                        aria-label={if has_note { tr!("Edit note") } else { tr!("Add note") }}
                        data-flx="user.profile.profile-card.profile-card-actions.note-button.note-click">
                        <ListPlusIcon className={cx![styles::iconMedium, styles::noteIconWrapper]}
                            data-flx="user.profile.profile-card.profile-card-actions.icon-medium" />
                    </button>
                </Tooltip>
            </FocusRing>
        </div>
    }
}

#[component]
pub fn ProfileCardContent(is_webhook: bool, children: Node) -> Node {
    jsx! {
        <div className={cx![content::contentSection, (is_webhook, content::contentSectionWebhook)]}
            data-flx="user.profile.profile-card.profile-card-content.content-section">
            {children}
        </div>
    }
}

#[component]
pub fn ProfileCardFooter(children: Node) -> Node {
    jsx! {
        <footer className={footer::footerSection} data-flx="user.profile.profile-card.profile-card-footer.footer-section">{children}</footer>
    }
}

#[component]
pub fn ProfileCardLayout(
    border_color: Str,
    show_preview_label: bool,
    hover_ref: Option<Callback<Option<web::Element>>>,
    class_name: Option<Str>,
    style: Option<Style>,
    children: Node,
) -> Node {
    jsx! {
        <div data-flx="user.profile.profile-card.profile-card-layout.div">
            {show_preview_label.then(|| jsx! {
                <div className={layout::previewLabel} data-flx="user.profile.profile-card.profile-card-layout.preview-label">
                    <Trans>"Profile preview"</Trans>
                </div>
            })}
            <div ref={hover_ref} className={cx![layout::profileCard, class_name]}
                style={style.unwrap_or_default().with("border-color", border_color)}
                data-flx="user.profile.profile-card.profile-card-layout.profile-card">
                {children}
            </div>
        </div>
    }
}

#[component]
pub fn ProfileCardUserInfo(
    display_name: Str,
    display_name_class_name: Option<Str>,
    user: Rc<User>,
    pronouns: Option<Str>,
    #[default(true)] show_username: bool,
    #[default(true)] is_clickable: bool,
    is_webhook: bool,
    on_click: Option<Callback>,
    actions: Node,
    username_actions: Node,
) -> Node {
    let name_ref = use_ref(|| None::<HtmlElement>);
    let is_overflowing =
        use_text_overflow(name_ref, Some(&display_name), TextOverflow { measure_text_range: true, ..Default::default() });
    let name = jsx! {
        <button ref={name_ref} type="button" onClick={on_click.clone()}
            className={cx![info::nameButton, display_name_class_name, (is_clickable, info::nameButtonClickable)]}
            style={style! { "--profile-display-name-length" => display_name.chars().count().max(1) as u32 }}
            data-flx="user.profile.profile-card.profile-card-user-info.name-button.display-name-click">
            {&display_name}
        </button>
    };
    let name = if is_overflowing { jsx! { <Tooltip text={&display_name}>{name}</Tooltip> } } else { name };
    let pronouns = pronouns.filter(|pronouns| !pronouns.is_empty());
    jsx! {
        <div className={info::userInfoContainer} data-flx="user.profile.profile-card.profile-card-user-info.user-info-container">
            <div className={info::nameRow} data-flx="user.profile.profile-card.profile-card-user-info.name-row">
                <FocusRing offset={-2} focusTarget={name_ref} ringTarget={name_ref}>{name}</FocusRing>
                <div className={info::badgeContainer} data-flx="user.profile.profile-card.profile-card-user-info.badge-container">
                    {(user.bot || is_webhook).then(|| jsx! { <UserTag className={info::userTagWrapper} system={user.system} /> })}
                </div>
                {(!actions.is_empty()).then(|| jsx! {
                    <div className={info::actionsContainer} data-flx="user.profile.profile-card.profile-card-user-info.actions-container">
                        {actions}
                    </div>
                })}
            </div>
            {show_username.then(|| jsx! {
                <div className={info::usernameRow} data-flx="user.profile.profile-card.profile-card-user-info.username-row">
                    <FocusRing offset={-2}>
                        <button type="button" onClick={on_click.clone()} className={info::usernameButton}
                            data-flx="user.profile.profile-card.profile-card-user-info.username-button.username-click">
                            {format_tag_for_streamer_mode(&user.tag())}
                        </button>
                    </FocusRing>
                    {username_actions}
                </div>
            })}
            {pronouns.map(|pronouns| jsx! {
                <div className={info::pronouns} data-flx="user.profile.profile-card.profile-card-user-info.pronouns">
                    <span className={info::srOnly} data-flx="user.profile.profile-card.profile-card-user-info.sr-only">
                        <Trans>"Pronouns: "</Trans>
                    </span>
                    {pronouns}
                </div>
            })}
        </div>
    }
}
