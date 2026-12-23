// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/shared/StatusSlate.tsx

use crate::{Button, ButtonVariant};
use css::StatusSlate as styles;
use icons::{Icon, IconRef};
use view::prelude::*;

/// `StatusAction::new(tr!("Try again"), retry)`
#[derive(Clone, PartialEq)]
pub struct StatusAction {
    pub text: Node,
    pub on_click: Callback,
    pub variant: ButtonVariant,
    pub fit_content: bool,
    pub submitting: bool,
}
impl StatusAction {
    pub fn new(text: impl IntoNode, on_click: impl Fn() + 'static) -> Self {
        let on_click = Callback::new(move |()| on_click());
        Self { text: text.into_node(), on_click, variant: ButtonVariant::Primary, fit_content: true, submitting: false }
    }
}

/// An icon, what is the matter, and what can be done about it.
#[component]
pub fn StatusSlate(
    icon: IconRef,
    title: Node,
    description: Node,
    #[default(Vec::new())] actions: Vec<StatusAction>,
    full_height: bool,
    icon_class_name: Option<Str>,
    icon_style: Option<Style>,
) -> Node {
    let buttons = actions.into_iter().enumerate().map(|(index, action)| jsx! {
        <Button key={index} variant={action.variant} fitContent={action.fit_content} onClick={action.on_click}
            disabled={action.submitting} submitting={action.submitting} data-flx="app.status-slate.button.click">
            {action.text}
        </Button>
    });
    let buttons: Vec<Node> = buttons.collect();
    jsx! {
        <div className={cx![styles::container, (full_height, styles::fullHeight)]} data-flx="app.status-slate.container">
            <Icon icon={icon} className={cx![styles::icon, icon_class_name]} style={icon_style} aria-hidden data-flx="app.status-slate.icon" />
            <h3 className={styles::title} data-flx="app.status-slate.title">{title}</h3>
            <p className={styles::description} data-flx="app.status-slate.description">{description}</p>
            {(!buttons.is_empty()).then(|| jsx! { <div className={styles::actions} data-flx="app.status-slate.actions">{buttons}</div> })}
        </div>
    }
}
