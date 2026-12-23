// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/SelectionFormattingToolbar.tsx

//! The buttons above a selected text: bold, italic and so on.

use super::composer_offsets::*;
use crate::core::commands::*;
use crate::core::dom::active_element;
use crate::core::editor::Editor;
use crate::core::update;
use css::SelectionFormattingToolbar as styles;
use icons::*;
use ui_base::floating::{FloatingPortal, Placement, Rect, Reference, VirtualElement};
use ui_base::hooks::{use_anti_shift_floating, AntiShiftOptions};
use ui_base::tooltip::{use_tooltip_portal_root, Tooltip};
use view::prelude::*;
use web_sys::{Element, HtmlElement};

struct FormatButton {
    icon: IconRef,
    wrapper: &'static str,
    label: &'static str,
}
const fn button(icon: IconRef, wrapper: &'static str, label: &'static str) -> FormatButton {
    FormatButton { icon, wrapper, label }
}
const FORMAT_COUNT: usize = 6;
static FORMATS: [FormatButton; FORMAT_COUNT] = [
    button(TextBIcon::ICON, "**", "Bold"),
    button(TextItalicIcon::ICON, "*", "Italic"),
    button(TextUnderlineIcon::ICON, "__", "Underline"),
    button(TextStrikethroughIcon::ICON, "~~", "Strikethrough"),
    button(CodeIcon::ICON, "`", "Inline code"),
    button(EyeSlashIcon::ICON, "||", "Spoiler"),
];
const SHORTCUT: &str = "Alt+F10";

type Toolbar = Ref<Option<HtmlElement>>;

fn is_within(container: Option<&HtmlElement>, target: Option<&Element>) -> bool {
    container.zip(target).is_some_and(|(container, target)| container.contains(Some(target)))
}
fn is_in_toolbar(toolbar: Toolbar, target: Option<&Element>) -> bool {
    toolbar.with(|toolbar| is_within(toolbar.as_ref(), target))
}
fn is_root(editor: &Editor, element: Option<&Element>) -> bool {
    editor.root_element().zip(element).is_some_and(|(root, element)| root.is_same_node(Some(element)))
}
/// Where the focus goes.
fn related(event: &web::Event) -> Option<Element> {
    event.unchecked_ref::<web::FocusEvent>().related_target()?.dyn_into().ok()
}

fn editor_selection_rect(editor: &Editor) -> Option<Rect> {
    let root = editor.root_element()?;
    let selection = root.owner_document()?.get_selection().ok()??;
    let range = selection.get_range_at(0).ok()?;
    let measured = range.get_bounding_client_rect();
    let is_ours = root.contains(range.common_ancestor_container().ok().as_ref());
    (is_ours && (measured.width() != 0.0 || measured.height() != 0.0)).then(|| measured.into())
}

fn shortcuts(element: &HtmlElement) -> Vec<String> {
    let written = element.get_attribute("aria-keyshortcuts").unwrap_or_default();
    written.split_whitespace().map(str::to_owned).collect()
}
fn add_shortcut(element: &HtmlElement) -> bool {
    let mut all = shortcuts(element);
    if all.iter().any(|shortcut| shortcut == SHORTCUT) {
        return false;
    }
    all.push(SHORTCUT.to_owned());
    element.set_attribute("aria-keyshortcuts", &all.join(" ")).is_ok()
}
fn remove_shortcut(element: &HtmlElement) {
    let mut all = shortcuts(element);
    all.retain(|shortcut| shortcut != SHORTCUT);
    let _ = match all.is_empty() {
        true => element.remove_attribute("aria-keyshortcuts"),
        false => element.set_attribute("aria-keyshortcuts", &all.join(" ")),
    };
}

/// What the toolbar is shown with, and the selection it works on while it has the focus itself.
#[derive(Clone, Copy, PartialEq)]
struct Shown {
    rect: State<Option<Rect>>,
    active: State<[bool; FORMAT_COUNT]>,
    focus_request: State<u32>,
    toolbar: Toolbar,
    saved_selection: Ref<Option<ComposerSelectionOffsets>>,
}

impl Shown {
    fn look(self, editor: &Editor) {
        if editor.root_element().is_none() {
            return self.rect.set(None);
        }
        let focused = active_element();
        let toolbar_has_focus = is_in_toolbar(self.toolbar, focused.as_ref());
        if update::selection().is_none_or(|selection| selection.is_collapsed()) {
            if !toolbar_has_focus || self.saved_selection.get().is_none() {
                self.rect.set(None);
            }
            return;
        }
        let found = query_composer_selection_wrappers(&FORMATS.each_ref().map(|it| (it.wrapper, it.wrapper)));
        if found.offsets.is_none() {
            return self.rect.set(None);
        }
        self.saved_selection.set(found.offsets);
        if !is_root(editor, focused.as_ref()) && !toolbar_has_focus {
            return self.rect.set(None);
        }
        self.active.set(std::array::from_fn(|index| found.wrapped[index]));
        if !toolbar_has_focus {
            self.rect.set(editor_selection_rect(editor));
        }
    }

    /// Hides it when neither the field nor the toolbar has the focus.
    fn hide_unless_focused(self, editor: &Editor) {
        let editor = editor.clone();
        view::queue_microtask(move || {
            let focused = active_element();
            if !is_root(&editor, focused.as_ref()) && !is_in_toolbar(self.toolbar, focused.as_ref()) {
                self.rect.set(None);
            }
        });
    }

    fn select_saved(self) {
        if let Some(saved) = self.saved_selection.get() {
            select_composer_range(saved.anchor, saved.focus);
        }
    }

    fn focus_button(self, index: usize) -> bool {
        let selector = format!("[data-format-index=\"{index}\"]");
        let button = self.toolbar.get().and_then(|toolbar| toolbar.query_selector(&selector).ok().flatten());
        let Some(button) = button else { return false };
        let _ = button.unchecked_ref::<HtmlElement>().focus();
        active_element().is_some_and(|focused| focused.is_same_node(Some(&button)))
    }
}

#[component]
pub fn SelectionFormattingToolbarPlugin(editor: Editor, enabled: bool) -> Node {
    let shown = Shown {
        rect: use_state(|| None),
        active: use_state(|| [false; FORMAT_COUNT]),
        focus_request: use_state(|| 0),
        toolbar: use_ref(|| None),
        saved_selection: use_ref(|| None),
    };
    use_effect(enabled, with!((editor) move || {
        if !enabled {
            shown.rect.set(None);
            shown.saved_selection.set(None);
            return Cleanup::NONE;
        }
        let (updated, blurred) = (editor.downgrade(), editor.downgrade());
        Cleanup::new(off_all([
            editor.on_update(move |_| {
                if let Some(editor) = updated.upgrade() {
                    editor.read_latest(|| shown.look(&editor));
                }
            }),
            editor.on_command(BLUR, Priority::Low, move |event| {
                if !is_in_toolbar(shown.toolbar, related(event).as_ref()) {
                    blurred.upgrade().iter().for_each(|editor| shown.hide_unless_focused(editor));
                }
                false
            }),
            editor.on_command(KEY_DOWN, Priority::High, move |event| {
                let has_other = event.ctrl_key() || event.meta_key() || event.shift_key();
                if event.key() != "F10" || !event.alt_key() || has_other || shown.toolbar.get().is_none() {
                    return false;
                }
                if update::selection().is_none_or(|selection| selection.is_collapsed()) {
                    return false;
                }
                shown.saved_selection.set(capture_selection_offsets());
                event.prevent_default();
                shown.focus_request.update(|request| *request += 1);
                true
            }),
        ]))
    }));
    use_effect(enabled, with!((editor) move || {
        enabled.then(|| {
            Cleanup::new(editor.on_root(|next, _| {
                let root = next.filter(|root| add_shortcut(root))?.clone();
                Some(Box::new(move || remove_shortcut(&root)))
            }))
        })
    }));
    match shown.rect.get() {
        Some(rect) if enabled => jsx! { <SelectionToolbarSurface editor={editor} rect={rect} shown={shown} /> },
        _ => Node::Empty,
    }
}

#[component]
fn SelectionToolbarSurface(editor: Editor, rect: Rect, shown: Shown) -> Node {
    let focus_index = use_state(|| 0_usize);
    let latest_rect = use_ref(|| rect);
    latest_rect.set(rect);
    let reference = use_memo((), || {
        let (root, editor) = (editor.root_element(), editor.clone());
        let measure = move || editor_selection_rect(&editor).unwrap_or_else(|| latest_rect.get());
        Reference::from(VirtualElement::new(root.as_deref(), measure))
    });
    let floating = use_anti_shift_floating(Some(reference), AntiShiftOptions {
        placement: Placement::TOP,
        offset_main_axis: 8.0,
        should_auto_update: true,
        ..AntiShiftOptions::default()
    });
    let (update, place) = (floating.update_position.clone(), floating.set_floating.clone());
    use_effect(rect, move || update.run());
    let is_ready = floating.state.is_ready;
    let request = shown.focus_request.get();
    use_layout_effect((request, is_ready), move || {
        if request > 0 && is_ready && shown.focus_button(focus_index.get()) {
            shown.focus_request.set(0);
        }
    });
    let portal_root = use_tooltip_portal_root(true, &view::dom::document());
    let set_toolbar = use_callback((), move |element: Option<Element>| {
        shown.toolbar.set(element.clone().map(JsCast::unchecked_into));
        place.call(element);
    });

    let key_down = with!((editor) move |event: KeyboardEvent| {
        let target = event.target_element().and_then(|target| target.get_attribute("data-format-index"));
        let at = target.and_then(|index| index.parse().ok()).unwrap_or(focus_index.get());
        let style = view::dom::window().get_computed_style(&event.current_target()).ok().flatten();
        let is_rtl = style.is_some_and(|style| style.get_property_value("direction").as_deref() == Ok("rtl"));
        let (next, previous) = ((at + 1) % FORMAT_COUNT, (at + FORMAT_COUNT - 1) % FORMAT_COUNT);
        let to = match event.key().as_str() {
            "ArrowRight" => if is_rtl { previous } else { next },
            "ArrowLeft" => if is_rtl { next } else { previous },
            "ArrowDown" => next,
            "ArrowUp" => previous,
            "Home" => 0,
            "End" => FORMAT_COUNT - 1,
            "Escape" => {
                event.prevent_default();
                editor.update(move || shown.select_saved());
                return editor.focus(None, false);
            }
            _ => return,
        };
        event.prevent_default();
        focus_index.set(to);
        shown.focus_button(to);
    });
    let blurred = with!((editor) move |event: FocusEvent| {
        let to = related(event.native().unchecked_ref());
        if !is_root(&editor, to.as_ref()) && !is_within(Some(&event.current()), to.as_ref()) {
            shown.hide_unless_focused(&editor);
        }
    });
    let active = shown.active.get();
    let buttons = FORMATS.iter().enumerate().map(|(index, format)| {
        let apply = with!((editor) move || {
            let wrapper = format.wrapper;
            editor.update(move || {
                if update::selection().is_none_or(|selection| selection.is_collapsed()) {
                    shown.select_saved();
                }
                wrap_composer_selection(wrapper, wrapper);
                shown.saved_selection.set(capture_selection_offsets());
            });
        });
        let is_active = active[index];
        let name = "lexical.composer.selection-formatting-toolbar.selection-toolbar-surface";
        jsx! {
            <Tooltip key={format.label} text={format.label}>
                <button
                    type="button"
                    className={cx![styles::button, is_active.then_some(styles::buttonActive)]}
                    aria-pressed={if is_active { "true" } else { "false" }}
                    aria-label={format.label}
                    tabIndex={if focus_index.get() == index { 0 } else { -1 }}
                    data-format-index={index.to_string()}
                    onFocus={move || focus_index.set(index)}
                    onPointerDown={move |event: PointerEvent| {
                        focus_index.set(index);
                        event.prevent_default();
                    }}
                    onClick={apply}
                    data-flx={format!("{name}.button.apply")}
                >
                    <Icon icon={format.icon} weight="bold" className={styles::icon} data-flx={format!("{name}.icon")} />
                </button>
            </Tooltip>
        }
    });
    let buttons: Vec<Node> = buttons.collect();
    let style = floating.style().merge(style! {
        "z-index" => "var(--z-index-tooltip)",
        "visibility" => if is_ready { "visible" } else { "hidden" },
    });
    jsx! {
        <FloatingPortal root={portal_root}>
            <flx-lexical-selection-formatting-toolbar
                ref={set_toolbar}
                className={cx!["flx-element", styles::toolbar]}
                role="toolbar"
                aria-label="Text formatting"
                aria-orientation="horizontal"
                aria-keyshortcuts={SHORTCUT}
                style={style}
                onBlur={blurred}
                onKeyDown={key_down}
                data-flx="lexical.composer.selection-formatting-toolbar.selection-toolbar-surface.toolbar"
            >
                {buttons}
            </flx-lexical-selection-formatting-toolbar>
        </FloatingPortal>
    }
}
