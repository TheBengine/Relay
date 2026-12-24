// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/modals/ChannelAccessGateModal.tsx

use crate::page::mature_content_channel_gate::agree;
use base::constants::channel_constants::channel_types::GUILD_LINK;
use base::tr;
use state::messaging::content_warning_utils::get_default_content_warning_text;
use state::guild::guild_mature_content_agree::{AgreementScope, MatureContentGateReason};
use state::guild_mature_content_agree;
use state::slots::ChannelAccessGate;
use ui::commands::modal_commands;
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant};
use view::prelude::*;

pub fn open(gate: ChannelAccessGate) {
    let key = gate.key.clone();
    modal_commands::push_with_key(move || jsx! { <ChannelAccessGateModal gate={gate.clone()} /> }, key);
}

#[component]
pub fn ChannelAccessGateModal(gate: ChannelAccessGate) -> Node {
    let initial_focus = use_ref(|| None::<HtmlElement>);
    let channel_id = gate.channel_id.or(gate.channel.as_ref().map(|channel| channel.id));
    let resolved = guild_mature_content_agree().get_resolved_context(channel_id, gate.guild_id);
    let scope = resolved.scope;
    let is_mature = resolved.effective_mature_content;
    let custom_warning = resolved.effective_warning_text.clone().filter(|text| !text.is_empty());
    let is_voice = gate.channel.as_ref().is_some_and(|channel| channel.is_voice_like());
    let is_link = gate.channel.as_ref().is_some_and(|channel| channel.kind == GUILD_LINK);
    let is_closed = gate.reason == MatureContentGateReason::MatureContentCheckRequired;
    let title = match scope {
        _ if is_closed || is_mature => tr!("Mature content"),
        AgreementScope::Guild => tr!("Community content warning"),
        AgreementScope::Category => tr!("Category content warning"),
        AgreementScope::Channel => tr!("Channel content warning"),
    };
    let body = if is_closed {
        match scope {
            AgreementScope::Guild => tr!("This mature community is not available to your account."),
            AgreementScope::Category => tr!("This mature category is not available to your account."),
            AgreementScope::Channel => tr!("This mature channel is not available to your account."),
        }
    } else if let Some(warning) = custom_warning {
        warning
    } else if !is_mature {
        get_default_content_warning_text()
    } else {
        match scope {
            AgreementScope::Guild => tr!("This community is marked for mature content and may contain material that may be inappropriate for some users."),
            AgreementScope::Category => tr!("This category is marked for mature content and may contain material that may be inappropriate for some users."),
            _ if is_voice => tr!("This voice channel is marked for mature content and may contain material that may be inappropriate for some users."),
            _ if is_link => tr!("This link channel is marked for mature content and may open material that may be inappropriate for some users."),
            _ => tr!("This channel is marked for mature content and may contain material that may be inappropriate for some users."),
        }
    };
    let footer = if gate.reason == MatureContentGateReason::ConsentRequired {
        let words = match () {
            () if is_mature => tr!("Proceed"),
            () if is_link => tr!("Open link"),
            () => tr!("Continue"),
        };
        let on_confirm = gate.on_confirm.clone();
        let confirm = move || {
            agree(scope, &resolved, channel_id);
            modal_commands::pop();
            if let Some(on_confirm) = &on_confirm {
                on_confirm();
            }
        };
        jsx! {
            <modal::Footer data-flx="channel.channel-access-gate-modal.modal-footer">
                <Button variant={ButtonVariant::Secondary} onClick={|| modal_commands::pop()}
                    data-flx="channel.channel-access-gate-modal.button.cancel">
                    {tr!("Cancel")}
                </Button>
                <Button ref={initial_focus} variant={if is_mature { ButtonVariant::Danger } else { ButtonVariant::Primary }}
                    onClick={confirm} data-flx="channel.channel-access-gate-modal.button.primary">
                    {words}
                </Button>
            </modal::Footer>
        }
    } else {
        // `Modal.DismissFooter` shows on phones only.
        Node::Empty
    };
    jsx! {
        <modal::Root size={ModalSize::Small} centered={true} onClose={|| modal_commands::pop()} initialFocusRef={initial_focus}
            data-flx="channel.channel-access-gate-modal.modal-root">
            <modal::Header title={title} data-flx="channel.channel-access-gate-modal.modal-header" />
            <modal::Content data-flx="channel.channel-access-gate-modal.modal-content">
                <modal::ContentLayout data-flx="channel.channel-access-gate-modal.modal-content-layout">
                    <modal::Description data-flx="channel.channel-access-gate-modal.modal-description">{body}</modal::Description>
                </modal::ContentLayout>
            </modal::Content>
            {footer}
        </modal::Root>
    }
}
