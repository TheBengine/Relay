// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/modals/ChannelDuplicateModal.tsx

use super::channel_create_modal_utils::{duplicate_channel, EXAMPLE_CHANNEL_NAME};
use base::constants::channel_constants::channel_types;
use base::{tr, Id};
use css::ChannelDuplicateModal as styles;
use shared::form_errors::form_submit;
use state::Channel;
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::components::form::{use_form, Form, Input, Rules};
use ui::dialogs::{modal, ModalSize};
use ui::{field, Button, ButtonVariant, Trans};
use view::prelude::*;

#[derive(Clone, PartialEq)]
struct FormInputs {
    name: String,
}

#[component]
fn ChannelDuplicateModal(guild: Id, channel: Rc<Channel>) -> Node {
    let form = use_form(|| FormInputs { name: channel.name.as_deref().unwrap_or_default().to_owned() });
    let submit = form_submit(form, "name", &["name"], with!((channel) move |data: FormInputs| {
        let channel = channel.clone();
        async move { duplicate_channel(guild, &channel, data.name, true).await }
    }));
    let label: Str = channel.name.as_ref().map_or_else(|| tr!("this channel"), |name| format!("#{name}").into());
    let helper = if channel.kind == channel_types::GUILD_VOICE {
        jsx! {
            <>
                <Trans>"The new voice channel will reuse the permissions, user limit, and bitrate from "</Trans>
                <strong data-flx="channel.channel-duplicate-modal.strong"><Trans>{label}</Trans></strong><Trans>"."</Trans>
            </>
        }
    } else {
        jsx! {
            <>
                <Trans>"The new channel will reuse the permissions from "</Trans>
                <strong data-flx="channel.channel-duplicate-modal.strong--2"><Trans>{label}</Trans></strong><Trans>"."</Trans>
            </>
        }
    };
    let footer = jsx! { <p className={styles::helperText} data-flx="channel.channel-duplicate-modal.helper-text">{helper}</p> };
    jsx! {
        <modal::Root size={ModalSize::Small} centered data-flx="channel.channel-duplicate-modal.modal-root">
            <Form onSubmit={submit} data-flx="channel.channel-duplicate-modal.form.submit">
                <modal::Header title={tr!("Duplicate channel")} data-flx="channel.channel-duplicate-modal.modal-header" />
                <modal::Content contentClassName={styles::content} data-flx="channel.channel-duplicate-modal.modal-content">
                    <Input data-flx="channel.channel-duplicate-modal.input" {..form.register(field!(name), Rules::new())} autoComplete="off"
                        autoFocus={true} error={form.error("name")} footer={footer} label={tr!("Channel name")} maxLength={100} minLength={1}
                        placeholder={EXAMPLE_CHANNEL_NAME} required={true} />
                </modal::Content>
                <modal::Footer data-flx="channel.channel-duplicate-modal.modal-footer">
                    <Button onClick={modal_commands::pop} variant={ButtonVariant::Secondary} data-flx="channel.channel-duplicate-modal.button.pop">
                        {tr!("Cancel")}
                    </Button>
                    <Button type="submit" submitting={form.is_submitting()} data-flx="channel.channel-duplicate-modal.button.submit">
                        {tr!("Create channel")}
                    </Button>
                </modal::Footer>
            </Form>
        </modal::Root>
    }
}

pub fn open(guild: Id, channel: Rc<Channel>) {
    modal_commands::push(move || jsx! { <ChannelDuplicateModal guild={guild} channel={&channel} /> });
}
