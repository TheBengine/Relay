// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/Modal.tsx

use super::modal_motion::*;
use super::use_modal_back_handler::use_modal_back_handler;
use super::use_modal_resize_pin::use_modal_resize_pin;
use crate::state::keyboard_mode;
use crate::state::overlay_stack::overlay_stack;
use crate::utils::modal_stack_context::MODAL_STACK_CONTEXT;
use crate::utils::modal_utils::*;
use base::texts;
use css::Modal as styles;
use icons::{Weight, XIcon};
use ui_base::accessibility::accessibility;
use ui_base::floating::{use_floating, FloatingFocusManager, FloatingOptions, FloatingOverlay, FloatingPortal, InitialFocus, ReturnFocus};
use ui_base::focus_ring::{set_rings_enabled, FocusRing, FocusRingScope};
use ui_base::motion;
use ui_base::overlay::dismiss_guard::was_pointer_down_inside;
use ui_base::overlay::use_portal_host;
use ui_base::scroller::{ScrollOverflow, Scroller};
use ui_base::state::live_resize::is_live_resizing;
use ui_base::state::popouts;
use view::prelude::*;

static MODAL_CONTEXT: Context<Option<ModalContextValue>> = Context::new(|| None);

fn use_modal_context() -> ModalContextValue {
    use_context(&MODAL_CONTEXT).expect("parts of a modal stand inside of a modal::Root")
}

fn is_ios() -> bool {
    let navigator = dom::window().navigator();
    let agent = navigator.user_agent().unwrap_or_default();
    ["iPhone", "iPad", "iPod"].iter().any(|name| agent.contains(name))
        || (navigator.platform().is_ok_and(|platform| platform == "MacIntel") && navigator.max_touch_points() > 1)
}

/// The window. It needs a `Header` or a `ScreenReaderLabel` inside, for its name.
#[component]
pub fn Root(
    children: Node,
    class_name: Option<Str>,
    #[default(ModalSize::Medium)] size: ModalSize,
    initial_focus_ref: Option<ElementRef>,
    /// Only makes a difference on phones.
    centered: bool,
    on_close: Option<Callback>,
    on_animation_complete: Option<Callback>,
    backdrop_slot: Node,
    #[default(ModalBackdropTone::Default)] backdrop_tone: ModalBackdropTone,
    #[default(ModalTransitionPreset::Default)] transition_preset: ModalTransitionPreset,
    disable_history_management: bool,
    #[rest] rest: Attrs,
) -> Node {
    let _ = centered;
    let surface = use_ref(|| None::<HtmlElement>);
    let floating = use_floating(FloatingOptions { open: Some(true), ..FloatingOptions::default() });
    let is_backdrop_contaminated = use_ref(|| false);
    let portal_host = use_portal_host();
    let document = portal_host.as_ref().and_then(|host| host.owner_document()).unwrap_or_else(dom::document);
    let place = use_context(&MODAL_STACK_CONTEXT);
    let still = accessibility().use_reduced_motion();
    let ModalLogic { context, handle_close, is_click_left_over } = use_modal_logic(on_close, &document);
    use_modal_resize_pin(floating.refs.floating, is_live_resizing(), still);
    use_modal_back_handler(handle_close.clone(), disable_history_management);
    let is_first = place.stack_index == 0;
    use_effect((is_first, document.clone()), with!((document) move || {
        if is_first {
            popouts().close_all_for_document(&document);
        }
    }));
    let should_animate_root = !still && transition_preset != ModalTransitionPreset::Instant;
    let is_root_animating = use_state(|| should_animate_root);
    let motion_spec = resolve_modal_motion_spec(transition_preset, still);
    let backdrop_spec = resolve_modal_backdrop_motion_spec(transition_preset, still, backdrop_tone);
    let labelled_by = context.labels.with(|labels| {
        let ids: Vec<&str> = labels.iter().map(|(_, id)| id.as_str()).collect();
        (!ids.is_empty()).then(|| ids.join(" "))
    });
    let acquired_z_index = use_state(|| None::<i32>);
    use_effect((), move || {
        acquired_z_index.set(Some(overlay_stack().acquire()));
        || overlay_stack().release()
    });
    let z_index = acquired_z_index.get().unwrap_or_else(|| overlay_stack().peek());
    let is_interactive = place.is_visible && place.is_topmost;

    let handle_backdrop_click = move |event: MouseEvent| {
        if event.target_element().as_ref() != Some(&event.current_target()) {
            return;
        }
        event.prevent_default();
        event.stop_propagation();
        if was_pointer_down_inside(surface.get().as_deref()) || is_backdrop_contaminated.get() {
            return;
        }
        is_backdrop_contaminated.set(true);
        view::set_timeout(100, move || is_backdrop_contaminated.set(false));
        if !is_click_left_over() {
            handle_close.run();
        }
    };
    let overlay_style = style! {
        "z-index" => z_index,
        "display" => "flex",
        "align-items" => "center",
        "justify-content" => "center",
        "pointer-events" => if is_interactive { "auto" } else { "none" },
    };
    let visibility = if place.is_visible { "visible" } else { "hidden" };
    let sized = match size {
        ModalSize::Medium => styles::medium,
        ModalSize::Small => styles::small,
        ModalSize::Large => styles::large,
        ModalSize::Xlarge => styles::xlarge,
        ModalSize::Fullscreen => styles::fullscreen,
    };
    jsx! {
        <FloatingPortal root={portal_host} data-flx="app.modal.floating-portal">
            {(place.needs_backdrop && place.is_visible).then(|| jsx! {
                <motion::Div
                    className={styles::modalBackdrop}
                    style={style! { "z-index" => z_index - 1 }}
                    initial={backdrop_spec.initial}
                    animate={backdrop_spec.animate}
                    exit={backdrop_spec.exit}
                    transition={backdrop_spec.transition}
                    data-flx="app.modal.modal-backdrop"
                />
            })}
            <FloatingOverlay
                lockScroll={is_interactive && !is_ios()}
                className="modal-backdrop"
                aria-hidden={!is_interactive}
                style={overlay_style}
                onClick={handle_backdrop_click}
                data-flx="app.modal.modal-backdrop.backdrop-click-event"
            >
                {(!backdrop_slot.is_empty()).then(|| jsx! {
                    <div className={styles::backdropSlot} data-flx="app.modal.backdrop-slot">{backdrop_slot}</div>
                })}
                <div
                    className={cx![styles::layer, (size == ModalSize::Fullscreen, styles::layerFullscreen)]}
                    style={style! { "opacity" => i32::from(place.is_visible), "visibility" => visibility }}
                    aria-labelledby={labelled_by}
                    aria-modal={true}
                    role="dialog"
                    data-flx="app.modal.layer"
                >
                    <FloatingFocusManager
                        context={floating.clone()}
                        initialFocus={initial_focus_ref.map_or(InitialFocus::Tabbable(0), InitialFocus::To)}
                        disabled={!is_interactive}
                        outsideElementsInert={is_interactive}
                        returnFocus={ReturnFocus::from(place.restore_focus_on_close && !place.is_stacked)}
                        visuallyHiddenDismiss={is_interactive}
                        getInsideElements={move || if is_interactive { modal_focus_inside_elements(&document) } else { Vec::new() }}
                    >
                        <div ref={&floating.set_floating} className={styles::focusLock} role="group" tabIndex={-1} data-flx="app.modal.focus-lock">
                            <div ref={surface} className={styles::surface} data-flx="app.modal.surface">
                                <FocusRingScope containerRef={surface}>
                                    <motion::Div
                                        className={cx![styles::root, (is_root_animating.get(), styles::rootAnimating), sized, class_name]}
                                        data-flx="app.modal.root"
                                        initial={motion_spec.initial}
                                        animate={motion_spec.animate}
                                        exit={motion_spec.exit}
                                        transition={motion_spec.transition}
                                        onAnimationStart={move || {
                                            set_rings_enabled(false);
                                            is_root_animating.set(should_animate_root);
                                        }}
                                        onAnimationComplete={move || {
                                            set_rings_enabled(rx::untracked(|| keyboard_mode().enabled()));
                                            is_root_animating.set(false);
                                            if let Some(told) = &on_animation_complete {
                                                told.run();
                                            }
                                        }}
                                        {..rest}
                                    >
                                        {MODAL_CONTEXT.provide(Some(context), children)}
                                    </motion::Div>
                                </FocusRingScope>
                            </div>
                        </div>
                    </FloatingFocusManager>
                </div>
            </FloatingOverlay>
        </FloatingPortal>
    }
}

#[component]
pub fn Header(
    title: Node,
    icon: Node,
    children: Node,
    /// `variant="dark"` in the source.
    dark: bool,
    hide_close_button: bool,
    on_close: Option<Callback>,
    id: Option<Str>,
    #[rest] rest: Attrs,
) -> Node {
    let context = use_modal_context();
    let heading_id = id.unwrap_or_else(|| context.default_label_id(LabelSource::Header));
    use_layout_effect(heading_id.clone(), with!((context, heading_id) move || context.register_label(LabelSource::Header, heading_id)));
    let close = on_close.unwrap_or(context.pop_owning_modal);
    let variant = if dark { styles::dark } else { styles::light };
    jsx! {
        <div className={cx![styles::layout, styles::header, variant]} data-flx="app.modal.header.layout" {..rest}>
            <div className={styles::headerInner} data-flx="app.modal.header.header-inner">
                <div className={styles::headerText} data-flx="app.modal.header.header-text">
                    {icon}
                    <h3 id={heading_id} data-flx="app.modal.header.h3">{title}</h3>
                </div>
                {(!hide_close_button).then(|| jsx! {
                    <FocusRing offset={-2} data-flx="app.modal.header.focus-ring">
                        <button type="button" aria-label={texts::CLOSE} onClick={move || close.run()} data-flx="app.modal.header.button.close">
                            <XIcon weight={Weight::Bold} width={24} height={24} data-flx="app.modal.header.x-icon" />
                        </button>
                    </FocusRing>
                })}
            </div>
            {children}
        </div>
    }
}

/// What scrolls between header and footer. More for the scroller goes in `{..rest}`.
#[component]
pub fn Content(
    children: Node,
    class_name: Option<Str>,
    content_class_name: Option<Str>,
    no_padding: bool,
    #[default(ScrollOverflow::Auto)] overflow: ScrollOverflow,
    #[default(true)] show_track: bool,
    #[rest] rest: Attrs,
) -> Node {
    jsx! {
        <Scroller key="modal-content-scroller" overflow={overflow} showTrack={show_track} contentClassName={content_class_name} className={cx![styles::content, (no_padding, styles::contentNoPadding), class_name]}
            data-flx="app.modal.content.content" {..rest}>
            {children}
        </Scroller>
    }
}

#[component]
pub fn Footer(children: Node, class_name: Option<Str>, stretch_buttons: bool, #[rest] rest: Attrs) -> Node {
    let class_name = cx![styles::layout, styles::footer, (stretch_buttons, styles::stretchButtons), class_name];
    jsx! { <div className={class_name} data-flx="app.modal.footer.layout" {..rest}>{children}</div> }
}

#[component]
pub fn FormFooter(children: Node, class_name: Option<Str>, stretch_buttons: bool, #[rest] rest: Attrs) -> Node {
    let class_name = cx![styles::layout, styles::formFooter, (stretch_buttons, styles::stretchButtons), class_name];
    jsx! { <div className={class_name} data-flx="app.modal.form-footer.layout" {..rest}>{children}</div> }
}

/// The name of a window without a header.
#[component]
pub fn ScreenReaderLabel(text: Node, id: Option<Str>) -> Node {
    let context = use_modal_context();
    let label_id = id.unwrap_or_else(|| context.default_label_id(LabelSource::ScreenReader));
    use_layout_effect(label_id.clone(), with!((label_id) move || context.register_label(LabelSource::ScreenReader, label_id)));
    jsx! {
        <span id={label_id} className={styles::screenReaderLabel} data-flx="app.modal.screen-reader-label.screen-reader-label">{text}</span>
    }
}

#[component]
pub fn InsetCloseButton(aria_label: Option<Str>, class_name: Option<Str>, #[rest] rest: Attrs) -> Node {
    jsx! {
        <div className={styles::insetCloseButtonContainer} data-flx="app.modal.inset-close-button.inset-close-button-container">
            <FocusRing offset={-2} data-flx="app.modal.inset-close-button.focus-ring">
                <button type="button" aria-label={aria_label.unwrap_or(texts::CLOSE.into())} className={cx![styles::insetCloseButton, class_name]}
                    data-flx="app.modal.inset-close-button.inset-close-button" {..rest}>
                    <XIcon weight={Weight::Bold} width={22} height={22} data-flx="app.modal.inset-close-button.x-icon" />
                </button>
            </FocusRing>
        </div>
    }
}

macro_rules! boxes {
    ($($name:ident $class:ident $flx:literal;)*) => {$(
        #[component]
        pub fn $name(children: Node, class_name: Option<Str>, #[rest] rest: Attrs) -> Node {
            jsx! { <div className={cx![styles::$class, class_name]} data-flx={$flx} {..rest}>{children}</div> }
        }
    )*};
}
boxes! {
    ContentLayout contentLayout "app.modal.content-layout.content-layout";
    Description description "app.modal.description.description";
    InputGroup inputGroup "app.modal.input-group.input-group";
}
