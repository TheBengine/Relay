// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::Scene;
use area_messages::page::barriers::Barrier;
use area_messages::page::mature_content_channel_gate::MatureContentChannelGate;
use area_messages::page::ChannelHeader;
use router::{Route, Router, RouterProvider};
use state::guild::guild_mature_content_agree::{AgreementScope, MatureContentGateReason};
use state::slots::{self, BarrierKind, ChannelAccessGate};
use view::prelude::*;

pub const SCENES: &[Scene] = &[
    ("page/barriers", || {
        jsx! { <div>
            <Barrier kind={BarrierKind::Default} />
            <Barrier kind={BarrierKind::SendMessageDisabled} />
        </div> }
    }),
    ("page/barriers-timed", || {
        jsx! { <div>
            <Barrier kind={BarrierKind::AccountTooNew(0.0)} />
            <Barrier kind={BarrierKind::NotMemberLongEnough(3_725_000.0)} />
            <Barrier kind={BarrierKind::TimedOut(65_000.0)} />
        </div> }
    }),
    ("page/gates", || {
        let gate = |reason, scope| jsx! { <MatureContentChannelGate reason={reason} scope={scope} /> };
        let scopes = [AgreementScope::Guild, AgreementScope::Category, AgreementScope::Channel];
        jsx! { <div>
            {scopes.map(|scope| gate(MatureContentGateReason::MatureContentCheckRequired, scope)).to_vec()}
            {scopes.map(|scope| gate(MatureContentGateReason::ConsentRequired, scope)).to_vec()}
        </div> }
    }),
    ("page/gate-windows", || {
        slots::CHANNEL_ACCESS_GATE.fill(area_messages::page::modals::channel_access_gate_modal::open);
        let open = |reason, key: &'static str| -> Box<dyn Fn()> {
            Box::new(move || slots::CHANNEL_ACCESS_GATE.call(ChannelAccessGate {
                channel: None,
                channel_id: None,
                guild_id: None,
                reason,
                on_confirm: None,
                key: key.into(),
            }))
        };
        super::dialogs::page(vec![
            ("consent", open(MatureContentGateReason::ConsentRequired, "a")),
            ("closed", open(MatureContentGateReason::MatureContentCheckRequired, "b")),
        ])
    }),
    ("page/header", header),
    ("page/header-members", || {
        routed(jsx! { <ChannelHeader leftContent={jsx! { <b>"Friends"</b> }} showMembersToggle={true} showPins={false} /> })
    }),
];

/// The header asks for the address.
pub fn routed(shown: Node) -> Node {
    let router = use_state(|| Router::new(Route::new("all"), "all")).get();
    jsx! { <RouterProvider router={router}>{shown}</RouterProvider> }
}

fn header() -> Node {
    let wide = use_state(|| true);
    routed(jsx! { <>
        <div style={style! { "width" => px(if wide.get() { 800 } else { 320 }) }}>
            <ChannelHeader leftContent={jsx! { <b>"Friends"</b> }} showMembersToggle={false} showPins={false} />
        </div>
        <button type="button" id="width" onClick={move || wide.set(!wide.get())}>"width"</button>
    </> })
}
