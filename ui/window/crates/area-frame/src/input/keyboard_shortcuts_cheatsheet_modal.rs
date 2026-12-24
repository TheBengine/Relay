// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/input/components/modals/KeyboardShortcutsCheatsheetModal.tsx

use base::tr;
use css::KeyboardShortcutsCheatsheetModal as styles;
use shared::keybind_sections::{chips_for_default_entry, sort_by_section_display_order, DEFAULT_KEYBIND_SECTIONS};
use ui_base::hooks::{use_element_overflow, OverflowAxis};
use state::input::input_keybind::{KeybindConfig, KeybindSection};
use state::input::keybind_resolution::get_suppressed_builtin_actions;
use state::input::keybind_utils::format_key_combo_parts;
use ui::dialogs::{modal, ModalSize};
use ui_base::tooltip::Tooltip;
use view::prelude::*;

type Chips = Vec<Str>;

struct Shortcut {
    action: &'static str,
    label: Str,
    chip_groups: Vec<Chips>,
}

fn section_label(section: KeybindSection) -> Str {
    match section {
        KeybindSection::Defaults => tr!("Default keybinds"),
        KeybindSection::Messages => tr!("Messages"),
        KeybindSection::Navigation => tr!("Navigation"),
        KeybindSection::DragAndDrop => tr!("Drag and drop"),
        KeybindSection::Chat => tr!("Chat"),
        KeybindSection::VoiceAndVideo => tr!("Voice and video"),
        KeybindSection::Accounts => tr!("Accounts"),
        KeybindSection::Misc => tr!("Miscellaneous"),
    }
}

fn chip_groups(entry: &KeybindConfig, has_custom_binding: bool) -> Vec<Chips> {
    let groups = if has_custom_binding {
        let combos = state::input_keybind().get_active_combos_for_action(entry.action);
        combos.iter().map(|combo| format_key_combo_parts(combo, false)).collect()
    } else {
        vec![chips_for_default_entry(entry, false)]
    };
    groups.into_iter().filter(|chips| !chips.is_empty()).collect()
}

fn shortcuts_of(section: KeybindSection) -> Vec<Shortcut> {
    let suppressed = get_suppressed_builtin_actions(&state::input_keybind().get_custom_keybinds());
    let defaults = state::input_keybind().get_defaults();
    let mut entries: Vec<_> =
        defaults.iter().filter(|entry| entry.section == section && !entry.hide_from_defaults).cloned().collect();
    sort_by_section_display_order(section, &mut entries);
    let shown = entries.iter().map(|entry| Shortcut {
        action: entry.action.as_str(),
        label: entry.label.clone(),
        chip_groups: chip_groups(entry, suppressed.contains(&entry.action)),
    });
    shown.filter(|shortcut| !shortcut.chip_groups.is_empty()).collect()
}

#[component]
fn ShortcutLabel(label: Str) -> Node {
    let element = use_state(|| None::<HtmlElement>);
    let label_ref = use_callback((), move |node: Option<web::Element>| element.set(node.map(JsCast::unchecked_into)));
    let is_overflowing = use_element_overflow(element.get().map(Into::into), OverflowAxis::Horizontal);
    jsx! {
        <Tooltip text={if is_overflowing { label.clone() } else { "".into() }} data-flx="input.keyboard-shortcuts-cheatsheet-modal.tooltip">
            <span ref={label_ref} className={styles::shortcutLabel} data-flx="input.keyboard-shortcuts-cheatsheet-modal.label">{label}</span>
        </Tooltip>
    }
}

fn draw_chip_groups(groups: &[Chips]) -> Node {
    let groups = groups.iter().enumerate().map(|(at, group)| {
        let chips = group.iter().enumerate().map(|(at, chip)| jsx! {
            <kbd className={styles::chip} key={format!("{at}-{chip}")} data-flx="input.keyboard-shortcuts-cheatsheet-modal.chip">{chip}</kbd>
        });
        jsx! {
            <div className={styles::chipGroup} key={format!("{at}-{}", group.join("-"))} data-flx="input.keyboard-shortcuts-cheatsheet-modal.chip-group">
                {chips.collect::<Vec<_>>()}
            </div>
        }
    });
    jsx! {
        <div className={styles::chipGroups} data-flx="input.keyboard-shortcuts-cheatsheet-modal.chip-groups">{groups.collect::<Vec<_>>()}</div>
    }
}

fn draw_section(section: KeybindSection) -> Node {
    let entries = shortcuts_of(section);
    if entries.is_empty() {
        return Node::Empty;
    }
    let rows = entries.iter().map(|entry| jsx! {
        <div className={styles::shortcutRow} key={entry.action} data-flx="input.keyboard-shortcuts-cheatsheet-modal.shortcut-row">
            <ShortcutLabel label={entry.label.clone()} />
            {draw_chip_groups(&entry.chip_groups)}
        </div>
    });
    jsx! {
        <section className={styles::section} key={section as usize} data-flx="input.keyboard-shortcuts-cheatsheet-modal.section">
            <h4 className={styles::sectionTitle} data-flx="input.keyboard-shortcuts-cheatsheet-modal.section-title">{section_label(section)}</h4>
            <div className={styles::shortcutRows} data-flx="input.keyboard-shortcuts-cheatsheet-modal.shortcut-rows">{rows.collect::<Vec<_>>()}</div>
        </section>
    }
}

#[component]
pub fn KeyboardShortcutsCheatsheetModal() -> Node {
    jsx! {
        <modal::Root size={ModalSize::Xlarge} data-flx="input.keyboard-shortcuts-cheatsheet-modal.modal-root">
            <modal::ScreenReaderLabel text={tr!("Keybinds")} />
            <modal::Content noPadding={true} className={styles::content} data-flx="input.keyboard-shortcuts-cheatsheet-modal.modal-content">
                <div className={styles::sections} data-flx="input.keyboard-shortcuts-cheatsheet-modal.sections">
                    {DEFAULT_KEYBIND_SECTIONS.map(draw_section).to_vec()}
                </div>
            </modal::Content>
        </modal::Root>
    }
}
