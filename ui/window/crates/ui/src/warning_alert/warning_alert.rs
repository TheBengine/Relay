// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/warning_alert/WarningAlert.tsx

use css::WarningAlert as styles;
use icons::WarningIcon;
use view::prelude::*;

#[derive(Clone, PartialEq)]
pub struct WarningAlertLink {
    pub label: Node,
    pub on_click: Callback,
}

#[component]
pub fn WarningAlert(
    title: Node,
    children: Node,
    link: Option<WarningAlertLink>,
    actions: Node,
    class_name: Option<Str>,
    #[rest] rest: Attrs,
) -> Node {
    jsx! {
        <div className={cx![styles::alert, class_name]} data-flx="ui.warning-alert.warning-alert.alert" {..rest}>
            <WarningIcon size={16} weight="fill" className={styles::icon} data-flx="ui.warning-alert.warning-alert.icon" />
            <div className={styles::content} data-flx="ui.warning-alert.warning-alert.content">
                {(!title.is_empty()).then(|| jsx! {
                    <h4 className={styles::title} data-flx="ui.warning-alert.warning-alert.title">{title}</h4>
                })}
                <p className={styles::text} data-flx="ui.warning-alert.warning-alert.text">{children}</p>
                {link.map(|link| jsx! {
                    <button type="button" className={styles::link} onClick={link.on_click} data-flx="ui.warning-alert.warning-alert.link.click.button">
                        {link.label}
                    </button>
                })}
                {(!actions.is_empty()).then(|| jsx! {
                    <div className={styles::actions} data-flx="ui.warning-alert.warning-alert.actions">{actions}</div>
                })}
            </div>
        </div>
    }
}
