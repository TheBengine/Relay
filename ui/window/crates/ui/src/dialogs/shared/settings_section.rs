// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/shared/SettingsSection.tsx

use crate::accordion::Accordion;
use css::SettingsSection as styles;
use view::prelude::*;

/// A titled part of a settings page. The settings window puts its link to the part in `link_button`.
/// With `is_advanced` it folds.
#[component]
pub fn SettingsSection(
    id: Str,
    title: Node,
    description: Node,
    actions: Node,
    inline_actions: bool,
    link_button: Node,
    is_advanced: bool,
    #[default(true)] default_expanded: bool,
    children: Node,
    class_name: Option<Str>,
) -> Node {
    if is_advanced {
        return jsx! {
            <Accordion id={id} title={title} description={description} defaultExpanded={default_expanded} className={class_name} headerAction={link_button}>
                {children}
            </Accordion>
        };
    }
    let has_actions = !actions.is_empty();
    let header = cx![
        styles::sectionHeader,
        has_actions.then_some(styles::sectionHeaderWithActions),
        (has_actions && inline_actions).then_some(styles::sectionHeaderInlineActions),
    ];
    jsx! {
        <section id={id} className={cx![styles::section, class_name]} data-flx="app.settings-section.section">
            <div className={header} data-flx="app.settings-section.section-header">
                <div className={styles::sectionHeaderText} data-flx="app.settings-section.section-header-text">
                    <div className={styles::sectionTitleRow} data-flx="app.settings-section.section-title-row">
                        <h3 className={styles::sectionTitle} data-flx="app.settings-section.section-title">{title}</h3>
                        {link_button}
                    </div>
                    {(!description.is_empty()).then(|| jsx! {
                        <p className={styles::sectionDescription} data-flx="app.settings-section.section-description">{description}</p>
                    })}
                </div>
                {has_actions.then(|| jsx! {
                    <div className={styles::sectionActions} data-flx="app.settings-section.section-actions">{actions}</div>
                })}
            </div>
            <div className={styles::sectionContent} data-flx="app.settings-section.section-content">{children}</div>
        </section>
    }
}
