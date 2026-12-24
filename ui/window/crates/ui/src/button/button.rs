// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/button/Button.tsx

use crate::FocusRing;
use css::Button as styles;
use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ButtonVariant {
    #[default]
    Primary,
    Secondary,
    Danger,
    Inverted,
    InvertedOutline,
    Ghost,
}

/// `icon` (with an `aria-label` or `aria-labelledby`) is for `square` ones, `children` for the rest.
/// Other attributes and handlers reach the `<button>`.
#[component]
pub fn Button(
    children: Node,
    icon: Node,
    class_name: Option<Str>,
    content_class_name: Option<Str>,
    disabled: bool,
    left_icon: Node,
    right_icon: Node,
    small: bool,
    compact: bool,
    super_compact: bool,
    square: bool,
    submitting: bool,
    #[default("button")] r#type: Str,
    #[default(ButtonVariant::Primary)] variant: ButtonVariant,
    fit_container: bool,
    fit_content: bool,
    recording: bool,
    match_skeleton_height: bool,
    #[rest] mut rest: Attrs,
) -> Node {
    let variant = match variant {
        ButtonVariant::Primary => styles::primary,
        ButtonVariant::Secondary => styles::secondary,
        ButtonVariant::Danger => styles::danger,
        ButtonVariant::Inverted => styles::inverted,
        ButtonVariant::InvertedOutline => styles::invertedOutline,
        ButtonVariant::Ghost => styles::ghost,
    };
    let (on_click, on_key_down) = (rest.take_handler("click"), rest.take_handler("keydown"));
    let on_pointer_down = rest.take_handler("pointerdown");
    // Base UI's button: pressing a disabled one does not take the focus away.
    let pointer_down = move |e: PointerEvent| {
        if disabled {
            e.prevent_default();
        } else if let Some(on_pointer_down) = &on_pointer_down {
            on_pointer_down.call(e.fired());
        }
    };
    let click = move |e: MouseEvent| {
        if disabled || submitting {
            e.prevent_default();
        } else if let Some(on_click) = &on_click {
            on_click.call(e.fired());
        }
    };
    let key_down = move |e: KeyboardEvent| {
        if disabled {
            return;
        }
        if let Some(on_key_down) = &on_key_down {
            on_key_down.call(e.fired());
        }
        if submitting && matches!(e.key().as_str(), "Enter" | " ") {
            e.prevent_default();
        }
    };
    jsx! {
        <FocusRing offset={-2.0} data-flx="ui.button.button.focus-ring">
            <button
                type={r#type}
                tabIndex={0}
                disabled={disabled}
                data-disabled={disabled.then_some("")}
                onClick={click}
                onKeyDown={key_down}
                onPointerDown={pointer_down}
                data-flx="ui.button.button.button.click"
                // The source hands the icon on to the element as well.
                icon={square.then_some("[object Object]")}
                {..rest}
                className={cx![
                    styles::button, variant, (small, styles::small), (compact, styles::compact),
                    (super_compact, styles::superCompact), (square, styles::square),
                    (fit_container, styles::fitContainer), (fit_content, styles::fitContent),
                    (recording, styles::recording), (match_skeleton_height, styles::matchSkeletonHeight), class_name,
                ]}
            >
                <div className={cx![content_class_name]} data-flx="ui.button.button.div">
                    <div className={styles::grid} data-flx="ui.button.button.grid">
                        <div className={cx![styles::iconWrapper, (submitting, styles::hidden)]} data-flx="ui.button.button.icon-wrapper">
                            {if square { icon } else { jsx! { <>{left_icon}{children}{right_icon}</> } }}
                        </div>
                        <div className={cx![styles::spinnerWrapper, (!submitting, styles::hidden)]} data-flx="ui.button.button.spinner-wrapper">
                            <span className={styles::spinner} data-flx="ui.button.button.spinner">
                                <span className={styles::spinnerInner} data-flx="ui.button.button.spinner-inner">
                                    <span className={styles::spinnerItem} data-flx="ui.button.button.span" />
                                    <span className={styles::spinnerItem} data-flx="ui.button.button.span--2" />
                                    <span className={styles::spinnerItem} data-flx="ui.button.button.span--3" />
                                </span>
                            </span>
                        </div>
                    </div>
                </div>
            </button>
        </FocusRing>
    }
}
