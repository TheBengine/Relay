// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/TypingUsers.tsx

use super::avatar_slot::{animate_avatar_slot_change, snapshot_avatar_slot, AvatarSlotLayout, AvatarSlotSnapshot};
use shared::messaging::typing::Typing;
use super::typing_text_fit::{measure_typing_text_fit, TypingTextFit};
use crate::typing::rolling_typing_text::{get_rolling_typing_announcement, get_rolling_typing_text};
use base::time::local_number;
use css::{Message as message_styles, TypingUsers as styles};
use shared::avatars::{avatar_stack_geometry::resolve_avatar_stack_geometry, AvatarStack};
use state::user::locale_utils::get_formatting_locale;
use state::{rolling_typing, users, Channel, User};
use std::rc::Rc;
use ui_base::accessibility::accessibility;
use view::prelude::*;

const TYPING_AVATAR_MAX_VISIBLE: usize = 3;
const TYPING_AVATAR_SIZE_PX: u32 = 12;
const TYPING_AVATAR_OVERFLOW_CAP: usize = 99;

pub fn use_presentable_typing_users(channel: &Channel) -> Vec<Rc<User>> {
    rolling_typing().get_typing_user_ids(channel.id).iter().filter_map(|user| users().get_user(*user)).collect()
}

/// `width_of`: what may not be overflowed, in place of `overflowContainerRef`.
#[component]
pub fn TypingUsers(
    channel: Rc<Channel>,
    #[default(true)] with_text: bool,
    #[default(true)] show_avatars: bool,
    width_of: Option<ElementRef>,
) -> Node {
    let typing_users = use_presentable_typing_users(&channel);
    let row = use_ref(|| None::<HtmlElement>);
    let text = use_ref(|| None::<HtmlElement>);
    let measure = use_ref(|| None::<HtmlElement>);
    let probe = use_ref(|| None::<HtmlElement>);
    let avatar_slot = use_ref(|| None::<HtmlElement>);
    let snapshot = use_ref(|| None::<AvatarSlotSnapshot>);
    let fit = use_state(TypingTextFit::default);
    let count = typing_users.len();
    let measures_overflow = with_text && count > 0;
    let typing_ids: Vec<_> = typing_users.iter().map(|user| user.id).collect();
    use_layout_effect((measures_overflow, width_of.clone(), typing_ids), move || {
        let container = width_of.and_then(|of| of.get()).and_then(|of| of.dyn_into::<HtmlElement>().ok());
        let parts = (row.get(), text.get(), measure.get(), probe.get());
        let (true, Some(container), (Some(row), Some(text), Some(measure), Some(probe))) = (measures_overflow, container, parts)
        else {
            fit.set(TypingTextFit::default());
            return None;
        };
        let evaluate = with!((container, measure) move || {
            fit.set(measure_typing_text_fit(&container, &row, &text, &measure, &probe, count));
        });
        evaluate();
        Some(ResizeWatch::new(&[container.as_ref(), measure.as_ref()], move |_| evaluate()))
    });
    let visible = if count > TYPING_AVATAR_MAX_VISIBLE { TYPING_AVATAR_MAX_VISIBLE - 1 } else { count };
    let hidden = count - visible;
    let reduced_motion = accessibility().use_reduced_motion();
    use_layout_effect(use_every_draw(), move || {
        let (Some(slot), Some(text)) = (avatar_slot.get(), text.get()) else {
            snapshot.set(None);
            return;
        };
        let width = slot.get_bounding_client_rect().width();
        let layout = AvatarSlotLayout { width, visible_count: visible, shows_overflow: hidden > 0 };
        if let Some(previous) = snapshot.take().filter(|previous| !reduced_motion && previous.layout.is_filled_differently(&layout)) {
            animate_avatar_slot_change(&slot, &text, previous, &layout);
        }
        snapshot.set(snapshot_avatar_slot(&slot, layout));
    });
    if count == 0 {
        return Node::Empty;
    }
    let animation_size = "var(--typing-indicator-animation-size)";
    let geometry = resolve_avatar_stack_geometry(TYPING_AVATAR_SIZE_PX, None);
    let slot_style = style! {
        "--typing-avatar-size" => geometry.size_rem,
        "--typing-avatar-overlap" => geometry.overlap_rem,
        "--typing-avatar-outline" => geometry.outline_rem,
        "--typing-avatar-step" => geometry.step_rem,
    };
    let avatars = (with_text && show_avatars).then(|| jsx! {
        <div ref={avatar_slot} className={cx![message_styles::typingAvatarContainer, styles::avatarSlot]} style={slot_style}
            data-flx="channel.typing-users.avatar-slot">
            <AvatarStack size={TYPING_AVATAR_SIZE_PX} maxVisible={visible}
                users={typing_users.iter().take(visible).cloned().collect::<Vec<_>>()}
                guildId={channel.guild_id} channelId={channel.id} />
            {(hidden > 0).then(|| jsx! {
                <span aria-hidden="true" className={styles::avatarOverflow} data-flx="channel.typing-users.avatar-overflow">
                    {local_number(hidden.min(TYPING_AVATAR_OVERFLOW_CAP) as f64, &get_formatting_locale(), r#"{"signDisplay":"always"}"#)}
                </span>
            })}
        </div>
    });
    let shown = fit.get();
    let words = with_text.then(|| jsx! {
        <>
            <span ref={text} aria-hidden="true" className={message_styles::typingText} data-flx="channel.typing-users.span">
                {get_rolling_typing_text(&typing_users, &channel, shown.overflowing, shown.display_names.as_deref())}
            </span>
            <span aria-hidden="true" className={styles::measureClip} data-flx="channel.typing-users.measure-clip">
                <span ref={measure} className={cx![message_styles::typingText, styles::measure]} data-flx="channel.typing-users.measure">
                    {get_rolling_typing_text(&typing_users, &channel, false, None)}
                </span>
                <span className={cx![message_styles::typingText, styles::measure]} data-flx="channel.typing-users.name-probe">
                    <span ref={probe} className={cx![styles::username, styles::probe]} data-flx="channel.typing-users.username" />
                </span>
            </span>
        </>
    });
    jsx! {
        <div className={cx![message_styles::typingContainer, message_styles::typingCluster, message_styles::typingClusterComposerStatus]}
            data-flx="channel.typing-users.div">
            <div ref={row} className={styles::composerStatus} data-flx="channel.typing-users.div--2">
                <div className={message_styles::typingIndicator} data-flx="channel.typing-users.div--3">
                    <Typing className={styles::typing} size={20.0}
                        style={style! { "height" => animation_size, "width" => animation_size }} />
                </div>
                {avatars}
                {words}
            </div>
        </div>
    }
}

/// A new number each time the component is drawn, for an effect without dependencies.
fn use_every_draw() -> u32 {
    let draws = use_ref(|| 0u32);
    draws.set(draws.get().wrapping_add(1));
    draws.get()
}

/// Says it to a screen reader.
#[component]
pub fn TypingAnnouncer(channel: Rc<Channel>) -> Node {
    let typing_users = use_presentable_typing_users(&channel);
    jsx! {
        <span className={styles::srOnly} aria-live="polite" aria-atomic="true" data-flx="channel.typing-users.announcer">
            {get_rolling_typing_announcement(&typing_users, &channel)}
        </span>
    }
}
