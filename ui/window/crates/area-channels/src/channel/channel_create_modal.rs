// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/modals/ChannelCreateModal.tsx

use super::channel_create_access_step::ChannelCreateAccessStep;
use super::channel_create_modal_utils::*;
use super::channel_icon::ChannelIcon;
use base::constants::channel_constants::channel_types;
use base::{tr, Id};
use css::ChannelCreateModal as styles;
use icons::{Icon, LockSimpleIcon, LockedAnnouncementChannelIcon, LockedForumChannelIcon, LockedTextChannelIcon, LockedVoiceChannelIcon};
use shared::form_errors::form_submit;
use state::{channels, guilds, thread_guilds, users};
use ui::commands::modal_commands;
use ui::components::form::{use_form, Form, Input, Rules, Switch};
use ui::dialogs::{modal, ModalSize};
use ui::radio_group::{OptionAlign, RadioGroup, RadioOption};
use ui::{field, Button, ButtonVariant};
use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Details,
    Access,
}

/// The sign of the channel to be, with a lock when it is private.
fn name_icon(kind: u32, private: bool) -> Node {
    if !private {
        return jsx! { <ChannelIcon kind={kind} className={styles::nameIcon} data_flx="channel.channel-create-modal.name-icon" /> };
    }
    let locked = match kind {
        channel_types::GUILD_VOICE => LockedVoiceChannelIcon::ICON,
        channel_types::GUILD_ANNOUNCEMENT => LockedAnnouncementChannelIcon::ICON,
        channel_types::GUILD_FORUM => LockedForumChannelIcon::ICON,
        _ => LockedTextChannelIcon::ICON,
    };
    jsx! { <Icon icon={locked} className={styles::nameIcon} aria-hidden="true" data-flx="channel.channel-create-modal.name-icon" /> }
}

fn type_option((option, checked): (RadioOption, bool)) -> Node {
    let kind = option.value.parse().unwrap_or(channel_types::GUILD_TEXT);
    jsx! {
        <span className={styles::typeOption} data-flx="channel.channel-create-modal.type-option">
            <span className={if checked { styles::typeIconSelected } else { styles::typeIcon }} data-flx="channel.channel-create-modal.type-icon">
                <ChannelIcon kind={kind} className={styles::typeGlyph} data_flx="channel.channel-create-modal.type-glyph" />
            </span>
            <span className={styles::typeText} data-flx="channel.channel-create-modal.type-text">
                <span className={styles::typeName} data-flx="channel.channel-create-modal.type-name">{option.name}</span>
                <span className={styles::typeDesc} data-flx="channel.channel-create-modal.type-desc">{option.desc}</span>
            </span>
        </span>
    }
}

/// Why the new channel will be 18+, if it will.
fn use_age_note(guild: Id, parent: Option<Id>) -> Option<Str> {
    let category = parent.and_then(|id| channels().get_channel(id)).filter(|parent| parent.kind == channel_types::GUILD_CATEGORY);
    match category.and_then(|category| Some((category.nsfw_override?, category))) {
        Some((false, _)) => None,
        Some((true, category)) => Some(tr!(
            "This channel will be 18+, same as the {categoryName} category. You can change this in the channel settings.",
            categoryName = category.name.clone().unwrap_or_default()
        )),
        None => guilds().get_guild(guild).filter(|guild| guild.nsfw).map(|_| {
            tr!("This channel will be 18+, same as the community. You can change this in the channel settings.")
        }),
    }
}

#[component]
fn ChannelCreateModal(guild: Id, parent: Option<Id>) -> Node {
    let step = use_state(|| Step::Details);
    let is_private = use_state(|| false);
    let access = use_state(Vec::<ChannelCreateOverwrite>::new);
    let form = use_form(|| FormInputs { name: String::new(), r#type: channel_types::GUILD_TEXT.to_string().into() });
    let kind_field = form.control(field!(r#type), Rules::new());
    let kind: u32 = kind_field.value.parse().unwrap_or(channel_types::GUILD_TEXT);
    let create_started = use_ref(|| false);
    let age_note = use_age_note(guild, parent);
    let submit = form_submit(form, "name", &["name"], move |data: FormInputs| async move {
        let (private, at) = rx::untracked(|| (is_private.get(), step.get()));
        if private && at == Step::Details {
            step.set(Step::Access);
            return Ok(());
        }
        if create_started.get() {
            return Ok(());
        }
        create_started.set(true);
        let overwrites = private.then(|| {
            let (mut members, me) = rx::untracked(|| (access.get(), users().current_user_id()));
            if let Some(id) = me.filter(|me| !members.iter().any(|one| one.kind == 1 && one.id == *me)) {
                members.push(ChannelCreateOverwrite { id, kind: 1 });
            }
            build_private_channel_overwrites(guild, data.r#type.parse().unwrap_or_default(), &members)
        });
        let made = create_channel(guild, data, parent, overwrites).await;
        if made.is_err() {
            create_started.set(false);
        }
        made
    });
    let submitting = form.is_submitting();
    let in_access = step.get() == Step::Access;
    let content = if in_access {
        jsx! { <ChannelCreateAccessStep guild={guild} selected={access.get()} onChange={move |chosen| access.set(chosen)} /> }
    } else {
        jsx! {
            <>
                <section className={styles::section} data-flx="channel.channel-create-modal.channel-type-section">
                    <h3 className={styles::sectionLabel} data-flx="channel.channel-create-modal.channel-type-label">{tr!("Channel type")}</h3>
                    <RadioGroup aria-label={tr!("Channel type selection")} value={kind_field.value.clone()} onChange={kind_field.on_change.clone()}
                        options={get_channel_type_options(thread_guilds().is_active(Some(guild)))} className={styles::typeGroup}
                        optionAlign={OptionAlign::Center} renderContent={Callback::new(type_option)}
                        data-flx="channel.channel-create-modal.radio-group.change" />
                </section>
                <Input data-flx="channel.channel-create-modal.input" {..form.register(field!(name), Rules::new())} autoComplete="off"
                    autoFocus={true} error={form.error("name")} label={tr!("Channel name")} leftIcon={name_icon(kind, is_private.get())}
                    maxLength={100} minLength={1} placeholder={EXAMPLE_CHANNEL_NAME} required={true} />
                {age_note.map(|note| jsx! { <p className={styles::ageNote} data-flx="channel.channel-create-modal.age-note">{note}</p> })}
                <Switch
                    label={jsx! {
                        <span className={styles::privateLabel} data-flx="channel.channel-create-modal.private-label">
                            <LockSimpleIcon size={16} weight="fill" className={styles::privateIcon} aria-hidden
                                data-flx="channel.channel-create-modal.lock-icon" />
                            {tr!("Private channel")}
                        </span>
                    }}
                    description={tr!("Only selected members and roles will be able to view this channel.")} value={is_private.get()}
                    onChange={move |private: bool| is_private.set(private)} data-flx="channel.channel-create-modal.switch.private" />
            </>
        }
    };
    let send = |text: Str| jsx! {
        <Button type="submit" submitting={submitting} data-flx="channel.channel-create-modal.button.submit">{text}</Button>
    };
    let buttons = if in_access {
        jsx! {
            <>
                <Button onClick={move || step.set(Step::Details)} variant={ButtonVariant::Secondary} data-flx="channel.channel-create-modal.button.back">
                    {tr!("Go back")}
                </Button>
                {send(if access.with(Vec::is_empty) { tr!("Skip") } else { tr!("Create channel") })}
            </>
        }
    } else {
        jsx! {
            <>
                <Button onClick={modal_commands::pop} variant={ButtonVariant::Secondary} data-flx="channel.channel-create-modal.button.pop">
                    {tr!("Cancel")}
                </Button>
                {send(if is_private.get() { tr!("Next") } else { tr!("Create channel") })}
            </>
        }
    };
    jsx! {
        <modal::Root size={ModalSize::Small} centered data-flx="channel.channel-create-modal.modal-root">
            <Form onSubmit={submit} data-flx="channel.channel-create-modal.form.submit">
                <modal::Header title={if in_access { tr!("Add members or roles") } else { tr!("Create channel") }}
                    data-flx="channel.channel-create-modal.modal-header" />
                <modal::Content contentClassName={styles::content} data-flx="channel.channel-create-modal.modal-content">{content}</modal::Content>
                <modal::Footer data-flx="channel.channel-create-modal.modal-footer">{buttons}</modal::Footer>
            </Form>
        </modal::Root>
    }
}

pub fn open(guild: Id, parent: Option<Id>) {
    modal_commands::push(move || jsx! { <ChannelCreateModal guild={guild} parent={parent} /> });
}
