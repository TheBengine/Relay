// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/accordion/Accordion.tsx

use crate::FocusRing;
use css::{Accordion as styles, SettingsSection as section};
use icons::CaretDownIcon;
use ui_base::accessibility::accessibility;
use ui_base::motion::{self, AnimatePresence, Transition};
use ui_base::target;
use ui_base::theme::rem_from_px;
use view::prelude::*;

/// With `expanded` it is controlled, else it starts as `default_expanded`.
#[component]
pub fn Accordion(
    id: Str,
    title: Node,
    description: Node,
    default_expanded: bool,
    expanded: Option<bool>,
    on_expanded_change: Option<Callback<bool>>,
    children: Node,
    class_name: Option<Str>,
    compact: bool,
    header_action: Node,
) -> Node {
    let internal = use_state(|| default_expanded);
    let content_id = format!("{id}-content");
    let title_id = format!("{id}-title-{}", use_id());
    let is_controlled = expanded.is_some();
    let expanded = expanded.unwrap_or_else(|| internal.get());
    // TODO: `useScrollAnchor` (features/ui/hooks) keeps the title where it is for 500 ms while what stands
    // above it in `[data-settings-scroll-container]` changes. It belongs in `ui_base::hooks`; `toggle` calls it first.
    let toggle = use_latest(move |()| {
        if !is_controlled {
            internal.set(!expanded);
        }
        if let Some(on_expanded_change) = &on_expanded_change {
            on_expanded_change.call(!expanded);
        }
    });
    let transition = if accessibility().use_reduced_motion() {
        Transition::none()
    } else {
        Transition::spring(460.0, 40.0).mass(0.8)
    };
    let closed = target! { "height" => 0, "opacity" => 0 };
    jsx! {
        <div className={cx![styles::accordion, class_name]} id={&id} data-flx="ui.accordion.accordion.accordion">
            <div className={styles::headerRow} data-flx="ui.accordion.accordion.header-row">
                <div className={styles::headerClickTarget} onClick={toggle.clone()} aria-hidden="true"
                    data-flx="ui.accordion.accordion.header-click-target.toggle.button" />
                <div className={styles::headerContent} data-flx="ui.accordion.accordion.header-content">
                    <div className={styles::titleRow} data-flx="ui.accordion.accordion.title-row">
                        <FocusRing offset={-2.0} data-flx="ui.accordion.accordion.title.focus-ring">
                            <button
                                type="button"
                                className={styles::titleButton}
                                onClick={toggle.clone()}
                                aria-expanded={expanded}
                                aria-controls={&content_id}
                                data-flx="ui.accordion.accordion.title-button.toggle.button"
                            >
                                <span
                                    id={&title_id}
                                    className={if compact { styles::compactTitle } else { section::sectionTitle }}
                                    data-flx="ui.accordion.accordion.title"
                                >
                                    {title}
                                </span>
                            </button>
                        </FocusRing>
                        {(!header_action.is_empty()).then(|| jsx! {
                            <div className={styles::headerAction} data-flx="ui.accordion.accordion.header-action">{header_action}</div>
                        })}
                    </div>
                    {(!description.is_empty()).then(|| jsx! {
                        <button
                            type="button"
                            className={styles::descriptionButton}
                            onClick={toggle.clone()}
                            aria-expanded={expanded}
                            aria-controls={&content_id}
                            aria-labelledby={&title_id}
                            data-flx="ui.accordion.accordion.description-button.toggle.button"
                        >
                            <span
                                className={if compact { styles::compactDescription } else { section::sectionDescription }}
                                data-flx="ui.accordion.accordion.description"
                            >
                                {description}
                            </span>
                        </button>
                    })}
                </div>
                <FocusRing offset={-2.0} data-flx="ui.accordion.accordion.caret.focus-ring">
                    <button
                        type="button"
                        className={styles::caretButton}
                        onClick={toggle}
                        aria-expanded={expanded}
                        aria-controls={&content_id}
                        aria-labelledby={&title_id}
                        data-flx="ui.accordion.accordion.caret-button.toggle.button"
                    >
                        <CaretDownIcon
                            className={cx![styles::caret, (expanded, styles::caretExpanded)]}
                            size={rem_from_px(20.0)}
                            weight="bold"
                            data-flx="ui.accordion.accordion.caret"
                        />
                    </button>
                </FocusRing>
            </div>
            <AnimatePresence initial={false} data-flx="ui.accordion.accordion.animate-presence">
                {expanded.then(|| jsx! {
                    <motion::Div
                        key="content"
                        id={&content_id}
                        className={styles::contentWrapper}
                        initial={&closed}
                        animate={target! { "height" => "auto", "opacity" => 1 }}
                        exit={&closed}
                        transition={transition}
                        data-flx="ui.accordion.accordion.content-wrapper"
                    >
                        <div className={styles::content} data-flx="ui.accordion.accordion.content">{children}</div>
                    </motion::Div>
                })}
            </AnimatePresence>
        </div>
    }
}
