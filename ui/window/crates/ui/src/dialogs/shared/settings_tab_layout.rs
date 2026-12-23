// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/shared/SettingsTabLayout.tsx

// Without the button that copies a link to the part (`relayOffers('page_links')` is false).

use css::{SettingsSection as section_styles, SettingsTabLayout as styles};
use view::prelude::*;

#[component]
pub fn SettingsTabContainer(children: Node, class_name: Option<Str>) -> Node {
    jsx! {
        <div className={cx![styles::container, class_name]} data-flx="app.settings-tab-layout.settings-tab-container.container">
            {children}
        </div>
    }
}

#[component]
pub fn SettingsTabContent(children: Node, class_name: Option<Str>) -> Node {
    jsx! {
        <div className={cx![styles::content, class_name]} data-flx="app.settings-tab-layout.settings-tab-content.content">{children}</div>
    }
}

#[component]
pub fn SettingsTabSection(
    id: Option<Str>,
    title: Node,
    description: Node,
    actions: Node,
    children: Node,
    class_name: Option<Str>,
) -> Node {
    let (has_title, has_description, has_actions) = (!title.is_empty(), !description.is_empty(), !actions.is_empty());
    jsx! {
        <div id={id} className={cx![styles::subsection, class_name]} data-flx="app.settings-tab-layout.settings-tab-section.subsection">
            {(has_title || has_description || has_actions).then(|| jsx! {
                <div className={section_styles::subsectionHeader} data-flx="app.settings-tab-layout.settings-tab-section.div">
                    {(has_title || has_actions).then(|| jsx! {
                        <div className={section_styles::sectionTitleRow} data-flx="app.settings-tab-layout.settings-tab-section.title-row">
                            {has_title.then(|| jsx! {
                                <h4 className={section_styles::subsectionTitle} data-flx="app.settings-tab-layout.settings-tab-section.h4">{title}</h4>
                            })}
                            {has_actions.then(|| jsx! {
                                <div className={section_styles::subsectionActions} data-flx="app.settings-tab-layout.settings-tab-section.actions">
                                    {actions}
                                </div>
                            })}
                        </div>
                    })}
                    {has_description.then(|| jsx! {
                        <p className={section_styles::subsectionDescription} data-flx="app.settings-tab-layout.settings-tab-section.p">
                            {description}
                        </p>
                    })}
                </div>
            })}
            <div className={section_styles::subsectionContent} data-flx="app.settings-tab-layout.settings-tab-section.div--2">{children}</div>
        </div>
    }
}
