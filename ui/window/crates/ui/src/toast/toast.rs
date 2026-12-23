// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/toast/Toast.tsx

use crate::state::toast::{ToastProps, ToastType};
use crate::utils::reduced_motion_animation::{reduced_motion_props, MotionAnimation};
use crate::utils::keyboard_utils::is_keyboard_activation_key;
use css::Toast as styles;
use icons::{CheckIcon, Weight, XIcon};
use ui_base::accessibility::accessibility;
use ui_base::motion::{self, Ease, Transition};
use ui_base::target;
use view::prelude::*;

const MINIMUM_TIMEOUT: i32 = 1500;

fn toast_motion() -> MotionAnimation {
    MotionAnimation {
        initial: target! { "opacity" => 0, "y" => -30 },
        animate: target! { "opacity" => 1, "y" => 0 },
        exit: target! { "opacity" => 0, "y" => -30 },
        transition: Transition::tween(0.2).ease(Ease::EaseOut),
    }
}

#[component]
pub(super) fn Toast(id: Str, toast: ToastProps, close_toast: Callback<Str>) -> Node {
    let ToastProps { kind, children, timeout, on_click, on_timeout, on_close } = toast;
    let close = use_callback((close_toast.clone(), id.clone()), move |()| close_toast.call(id.clone()));
    let timeout = timeout.unwrap_or(MINIMUM_TIMEOUT).max(MINIMUM_TIMEOUT);
    let timed_out = on_timeout.unwrap_or_else(|| close.clone());
    use_effect((timeout, timed_out.clone()), move || Timer::after(timeout, move || timed_out.run()));
    use_effect(on_close.clone(), move || {
        move || {
            if let Some(on_close) = on_close {
                on_close.run();
            }
        }
    });
    let pressed = on_click.unwrap_or(close);
    let moves = reduced_motion_props(toast_motion(), accessibility().use_reduced_motion());
    let is_error = kind == ToastType::Error;
    jsx! {
        <motion::Div
            onClick={with!((pressed) move || pressed.run())}
            onKeyDown={move |e: KeyboardEvent| {
                if is_keyboard_activation_key(&e.key()) {
                    e.prevent_default();
                    pressed.run();
                }
            }}
            className={cx![styles::toast, styles::toastDesktop]}
            role={if is_error { "alert" } else { "status" }}
            aria-live={if is_error { "assertive" } else { "polite" }}
            aria-atomic="true"
            tabIndex={0}
            data-flx="ui.toast.toast.toast.click"
            initial={moves.initial}
            animate={moves.animate}
            exit={moves.exit}
            transition={moves.transition}
        >
            {(kind == ToastType::Success).then(|| jsx! {
                <CheckIcon weight={Weight::Bold} className={cx![styles::icon, styles::iconSuccess, styles::iconDesktop]} data-flx="ui.toast.toast.icon" />
            })}
            {is_error.then(|| jsx! {
                <XIcon weight={Weight::Bold} className={cx![styles::icon, styles::iconError, styles::iconDesktop]} data-flx="ui.toast.toast.icon--2" />
            })}
            <span className={cx![styles::text, styles::textDesktop]} data-flx="ui.toast.toast.text">{children}</span>
        </motion::Div>
    }
}
