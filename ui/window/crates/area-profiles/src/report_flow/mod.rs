// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/moderation/utils/ReportActionUtils.tsx

//! Reporting a message, a person or a community.

mod failures;
mod flows;
mod modal;
mod screens;
mod target;
mod walk;

use modal::ReportFlowModal;
use state::slots;
use target::Context;
use ui::commands::modal_commands;
use view::prelude::*;

fn open(context: Context, on_finish: Option<Callback>) {
    modal_commands::push(modal_commands::modal(move || jsx! {
        <ReportFlowModal context={context.clone()} onFinish={on_finish.clone()} />
    }));
}

pub fn register() {
    flows::register();
    slots::REPORT_MESSAGE.fill(|report| {
        let on_finish = report.on_finish.map(|on_finish| Callback::new(move |()| on_finish()));
        open(Context::Message(report.message), on_finish);
    });
    slots::OPEN_REPORT.fill(|about| open(Context::About(about), None));
}
