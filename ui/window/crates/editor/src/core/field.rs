// SPDX-License-Identifier: AGPL-3.0-or-later
// From libs/@lexical/react/src/shared/LexicalContentEditableElement.tsx, LexicalContentEditable.tsx,
// shared/useReactDecorators.tsx and libs/@lexical/text/src/canShowPlaceholder.ts

//! The element people write in, as a component.

use super::commands::off_all;
use super::editor::Editor;
use super::node::{Paragraph, ROOT};
use super::update::UpdateOptions;
use super::update::{self, tag};
use super::theme::Theme;
use super::node::Key;
use view::prelude::*;

/// `<LexicalComposer>`: the field for as long as the component is shown. `fill` writes the first text.
pub fn use_editor(theme: Theme, editable: bool, fill: impl FnOnce() + 'static) -> Editor {
    use_memo((), || {
        let editor = Editor::new(theme, editable);
        editor.update_with(UpdateOptions::tag(tag::HISTORY_MERGE), fill);
        editor
    })
}

/// `initialEditorState: undefined`
pub fn empty_paragraph() {
    if ROOT.first_child().is_none() {
        let paragraph = Key::paragraph();
        ROOT.append(&[paragraph]);
        if update::selection().is_some() {
            paragraph.select_end();
        }
    }
}

fn use_editable(editor: &Editor) -> bool {
    let editable = use_state(|| editor.is_editable());
    use_layout_effect((), {
        let editor = editor.clone();
        move || {
            editable.set(editor.is_editable());
            Cleanup::new(editor.on_editable(move |now| editable.set(now)))
        }
    });
    editable.get()
}

fn can_show_placeholder(editor: &Editor) -> bool {
    editor.read_latest(|| {
        if editor.is_composing() || !ROOT.text_content().is_empty() {
            return false;
        }
        let children = ROOT.children();
        children.len() <= 1
            && children.iter().all(|block| {
                block.is::<Paragraph>() && block.children().iter().all(|child| child.is_text())
            })
    })
}

#[component]
fn Placeholder(editor: Editor, bare: bool, children: Node) -> Node {
    let shown = use_state(|| can_show_placeholder(&editor));
    use_layout_effect((), with!((editor) move || {
        let look = move |editor: &Editor| shown.set(can_show_placeholder(editor));
        look(&editor);
        let (update, editable) = (editor.downgrade(), editor.downgrade());
        Cleanup::new(off_all([
            editor.on_update(move |_| {
                update.upgrade().iter().for_each(look);
            }),
            editor.on_editable(move |_| {
                editable.upgrade().iter().for_each(look);
            }),
        ]))
    }));
    if !shown.get() {
        return Node::Empty;
    }
    if bare {
        return children;
    }
    jsx! { <div aria-hidden="true">{children}</div> }
}

/// `<ContentEditable>`. Attributes and events go to the element.
#[component]
pub fn ContentEditable(
    editor: Editor,
    class_name: Option<Str>,
    tab_index: Option<i32>,
    placeholder: Option<Node>,
    /// `<PlainTextPlugin placeholder>`: without an element around it.
    bare_placeholder: bool,
    #[rest] rest: Attrs,
) -> Node {
    let editable = use_editable(&editor);
    let attach = use_callback((), with!((editor) move |element: Option<web::Element>| {
        editor.set_root_element(element.as_ref().map(JsCast::unchecked_ref));
    }));
    let autocomplete = (!editable).then_some("none");
    let tab_index = tab_index.or((!editable).then_some(-1));
    jsx! {
        <>
            <div
                className={class_name}
                contentEditable={if editable { "true" } else { "false" }}
                ref={attach}
                role="textbox"
                spellCheck="true"
                tabIndex={tab_index}
                aria-autocomplete={autocomplete}
                aria-readonly={(!editable).then_some("true")}
                {..rest}
            />
            {placeholder.map(|placeholder| jsx! {
                <Placeholder editor={&editor} bare={bare_placeholder}>{placeholder}</Placeholder>
            })}
        </>
    }
}

#[component]
fn Decorated(element: HtmlElement, children: Node) -> Node {
    portal(children, &element)
}

/// What the field's nodes draw with components, each in its own element.
#[component]
pub fn Decorators(editor: Editor) -> Node {
    let changes = use_state(|| 0_u32);
    use_layout_effect((), with!((editor) move || {
        let again = move || changes.update(|count| *count = count.wrapping_add(1));
        again();
        Cleanup::new(off_all([
            editor.on_decorators(move |_| again()),
            editor.on_root(move |_, _| {
                again();
                None
            }),
        ]))
    }));
    changes.get();
    let drawn = editor.decorators().into_iter().filter_map(|(key, class)| {
        let (element, node) = (editor.element_of(key)?, class.decorate()?);
        Some(jsx! { <Decorated key={key.0.to_string()} element={element}>{node}</Decorated> })
    });
    jsx! { <>{drawn.collect::<Vec<_>>()}</> }
}
