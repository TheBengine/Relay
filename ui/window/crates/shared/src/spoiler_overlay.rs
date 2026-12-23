// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/shared/SpoilerOverlay.tsx

use base::tr;
use css::SpoilerOverlay as styles;
use ui::FocusRing;
use view::prelude::*;

#[component]
pub fn SpoilerOverlay(
    hidden: bool,
    on_reveal: Callback,
    label: Option<Str>,
    inline: bool,
    class_name: Option<&'static str>,
    children: Node,
) -> Node {
    let wrapper = use_ref(|| None::<web::HtmlDivElement>);
    let pending_focus_handoff = use_ref(|| false);
    let reveal = with!((on_reveal) move || {
        pending_focus_handoff.set(true);
        on_reveal.run();
    });
    use_layout_effect(hidden, move || {
        let pending = pending_focus_handoff.get();
        pending_focus_handoff.set(false);
        if let Some(wrapper) = wrapper.get().filter(|_| pending && !hidden) {
            let options = web::FocusOptions::new();
            options.set_prevent_scroll(true);
            let _ = wrapper.focus_with_options(&options);
        }
    });
    jsx! {
        <div
            ref={wrapper}
            tabIndex={-1}
            className={cx![styles::container, (inline, styles::inline), (hidden, styles::hidden), class_name]}
            data-flx="app.spoiler-overlay.container"
        >
            <div className={styles::content} aria-hidden={hidden} data-flx="app.spoiler-overlay.content">{children}</div>
            {hidden.then(|| jsx! {
                <FocusRing offset={-2.0}>
                    <button
                        type="button"
                        className={styles::overlayButton}
                        onClick={reveal}
                        aria-label={label.clone().unwrap_or_else(|| tr!("Reveal spoiler"))}
                        data-flx="app.spoiler-overlay.overlay-button.reveal"
                    >
                        <span className={styles::overlayLabel} data-flx="app.spoiler-overlay.overlay-label">
                            {label.unwrap_or_else(|| tr!("Spoiler"))}
                        </span>
                    </button>
                </FocusRing>
            })}
        </div>
    }
}
