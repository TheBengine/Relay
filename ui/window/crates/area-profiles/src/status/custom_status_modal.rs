// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/CustomStatusModal.tsx and user/hooks/useCustomStatusDraft.tsx

use super::custom_status_display::custom_emoji_url;
use crate::card::profile_preview::ProfilePreview;
use base::time::days_between;
use base::wire::UserSettings;
use base::{tr, Id};
use css::CustomStatusModal as styles;
use icons::{SmileyIcon, XIcon};
use shared::use_should_animate::{use_should_animate, ShouldAnimateKind};
use state::app::time_window_presets::*;
use state::expressions::emoji_utils::get_emoji_url;
use state::expressions::skin_tone_utils::get_skin_toned_surrogate;
use state::slots::{self, EmojiPick};
use state::user::account_limit_utils::handle_account_limited_error;
use state::user::custom_status::{build_draft_status, normalize_custom_status, to_api_custom_status_payload, CustomStatus};
use state::user::date_formatting::{get_formatted_short_date, get_formatted_time};
use state::user::locale_utils::get_current_locale;
use state::user::user_settings_commands;
use state::{emoji, user_settings, users};
use ui::button::{Button, ButtonVariant};
use ui::character_counter::CharacterCountAnnouncer;
use ui::combobox::{Combobox, ComboboxOption, MaxMenuHeight};
use ui::commands::modal_commands;
use ui::components::form::Input;
use ui::dialogs::{modal, ModalSize};
use ui::utils::relative_day_labels::relative_day_label_lower;
use ui::Trans;
use ui_base::floating::Placement;
use ui_base::focus_ring::FocusRing;
use ui_base::popover::{Popout, PopoutAnimation, PopoutRender};
use view::prelude::*;

const TEXT_LIMIT: usize = 128;

/// "today at 20:15", in brackets behind how long it is.
fn label_with_time(option: &ComboboxOption, from: f64) -> Node {
    let minutes = option.value.as_deref().and_then(TimeWindowKey::parse).and_then(TimeWindowKey::minutes);
    let Some(minutes) = minutes else { return jsx! { <>{&option.label}</> } };
    let target = from + minutes * 60_000.0;
    let day: Str = match days_between(target, from) {
        offset @ (0 | 1) => relative_day_label_lower(&get_current_locale(), offset as i32).into(),
        _ => get_formatted_short_date(target),
    };
    let when = tr!("{dayLabel} at {timeString}", dayLabel = day, timeString = get_formatted_time(target));
    jsx! { <>{&option.label} " (" {when} ")"</> }
}

/// The emoji on the button that chooses it; `None` while it has none that can be shown.
fn use_emoji_preview(status: Option<&CustomStatus>) -> Option<Node> {
    let moves = use_should_animate(ShouldAnimateKind::Emoji, true, false, false);
    let status = status?;
    if let Some(emoji) = status.emoji_id.and_then(|id| emoji().get_emoji_by_id(id)) {
        let url = custom_emoji_url(status.emoji_id?, emoji.animated && moves);
        return Some(jsx! {
            <img src={url} alt={&emoji.name} className={styles::emojiPreviewImage} data-flx="user.custom-status-emoji-preview.custom" />
        });
    }
    let name = status.emoji_name.as_ref()?;
    Some(jsx! {
        <img src={get_emoji_url(name)?} alt={name} className={styles::emojiPreviewImage} data-flx="user.custom-status-emoji-preview.unicode" />
    })
}

#[component]
pub fn CustomStatusModal() -> Node {
    let initial = use_ref(|| untracked(|| normalize_custom_status(user_settings().custom_status().as_ref()))).get();
    let current_user = users().current_user();
    let first = initial.clone().unwrap_or_default();
    let text = use_state(|| first.text.unwrap_or_default());
    let chosen = use_state(|| (first.emoji_id, first.emoji_name));
    let is_saving = use_state(|| false);
    let picker_open = use_state(|| false);
    let emoji_button = use_ref(|| None::<HtmlElement>);
    let mounted_at = use_ref(base::time::now).get();
    let expiration = use_state(|| match &initial {
        Some(status) => get_time_window_key_for_expires_at(status.expires_at, false, mounted_at, DEFAULT_TIME_WINDOW_KEY),
        None => DEFAULT_TIME_WINDOW_KEY,
    });
    let status_text = text.get();
    let (emoji_id, emoji_name): (Option<Id>, Option<Str>) = chosen.get();
    let draft = move |expires_at: Option<f64>| {
        let (id, name) = chosen.get();
        build_draft_status(text.get().trim(), id, name, expires_at)
    };
    let draft_status = build_draft_status(status_text.trim(), emoji_id, emoji_name, None);
    let emoji_preview = use_emoji_preview(draft_status.as_ref());
    let saving = is_saving.get();

    let save = move || {
        if is_saving.get() {
            return;
        }
        is_saving.set(true);
        view::spawn(async move {
            let expires_at = expiration.get().minutes().map(|minutes| base::time::now() + minutes * 60_000.0);
            let payload = to_api_custom_status_payload(draft(expires_at).as_ref());
            let answer = user_settings_commands::update(UserSettings { custom_status: payload.into(), ..Default::default() }).await;
            is_saving.set(false);
            match answer {
                Ok(()) => modal_commands::pop(),
                Err(error) => drop(handle_account_limited_error(&error)),
            }
        });
    };
    let clear = move || {
        text.set(Str::default());
        chosen.set((None, None));
    };
    let picker = move |render: PopoutRender| {
        let close = Callback::new(move |()| {
            picker_open.set(false);
            render.on_close.run();
        });
        let on_select = with!((close) move |(emoji, _): (std::rc::Rc<state::emoji::emoji_types::FlatEmoji>, bool)| {
            chosen.set(match emoji.id {
                Some(id) => (Some(id), Some(emoji.name.clone())),
                None => (None, Some(get_skin_toned_surrogate(&emoji).into())),
            });
            close.run();
            true
        });
        slots::EMOJI_PICKER.call(EmojiPick { on_select: Callback::new(on_select), on_close: close, channel: None, as_reaction: false })
    };
    let picker_label = if emoji_preview.is_some() { tr!("Change emoji") } else { tr!("Choose an emoji") };
    let left = jsx! {
        <Popout position={Placement::BOTTOM_START} animationType={PopoutAnimation::None} offsetMainAxis={8.0} offsetCrossAxis={0.0}
            onOpen={move || picker_open.set(true)} onClose={move || picker_open.set(false)} returnFocusRef={emoji_button} render={picker}>
            <FocusRing offset={-2} enabled={!saving}>
                <button ref={emoji_button} type="button"
                    className={cx![styles::emojiTriggerButton, (picker_open.get(), styles::emojiTriggerButtonActive)]}
                    aria-label={picker_label} aria-haspopup="dialog" aria-expanded={picker_open.get()} disabled={saving}
                    data-flx="user.custom-status-modal.emoji-trigger-button">
                    {emoji_preview.unwrap_or_else(|| jsx! {
                        <SmileyIcon size={22} weight="fill" aria-hidden="true" data-flx="user.custom-status-modal.smiley-icon" />
                    })}
                </button>
            </FocusRing>
        </Popout>
    };
    let right = draft_status.is_some().then(|| jsx! {
        <FocusRing offset={-2} enabled={!saving}>
            <button type="button" className={styles::clearButtonIcon} onClick={clear} disabled={saving}
                aria-label={tr!("Clear custom status")} data-flx="user.custom-status-modal.clear-button-icon.clear-draft">
                <XIcon size={16} weight="bold" data-flx="user.custom-status-modal.x-icon" />
            </button>
        </FocusRing>
    });
    let on_input = move |event: AnyEvent| {
        let typed = event.value();
        text.set(base::text::utf16_truncate(&typed, TEXT_LIMIT).to_owned().into());
    };
    let length = base::text::utf16_len(&status_text);
    let empty = || CustomStatus { text: Some("\u{200B}".into()), ..Default::default() };
    let options: Vec<ComboboxOption> = get_time_window_presets(false, true)
        .into_iter()
        .map(|preset| ComboboxOption::new(preset.key.as_str(), time_window_label(preset.key)))
        .collect();
    let choose = move |value: Option<Str>| {
        if let Some(key) = value.as_deref().and_then(TimeWindowKey::parse) {
            expiration.set(key);
        }
    };
    jsx! {
        <modal::Root onClose={|| modal_commands::pop()} size={ModalSize::Medium} className={styles::modalRoot}
            data-flx="user.custom-status-modal.modal-root">
            <modal::ScreenReaderLabel text={tr!("Set your status")} />
            <modal::Header title={tr!("Set your status")} data-flx="user.custom-status-modal.modal-header" />
            <modal::Content data-flx="user.custom-status-modal.modal-content">
                <div className={styles::previewSection} data-flx="user.custom-status-modal.preview-section">
                    {current_user.map(|user| jsx! {
                        <ProfilePreview user={user} showMessageButton={false} showPreviewLabel={false}
                            previewCustomStatus={Some(draft_status.unwrap_or_else(empty))} />
                    })}
                </div>
                <div className={styles::statusInputWrapper} data-flx="user.custom-status-modal.status-input-wrapper">
                    <div className={styles::characterCount} aria-hidden="true" data-flx="user.custom-status-modal.character-count">
                        {format!("{length}/{TEXT_LIMIT}")}
                    </div>
                    <Input id="custom-status-text" value={status_text} onChange={on_input} maxLength={TEXT_LIMIT as u32}
                        placeholder={tr!("What's happening?")} leftElement={left} rightElement={right}
                        data-flx="user.custom-status-modal.custom-status-text.set-status-text" />
                    <CharacterCountAnnouncer currentLength={length as i64} maxLength={TEXT_LIMIT as i64} />
                </div>
            </modal::Content>
            <modal::Footer className={styles::footer} stretchButtons data-flx="user.custom-status-modal.footer">
                <div className={styles::expirationSelectWrapper} data-flx="user.custom-status-modal.expiration-select-wrapper">
                    <label className={styles::expirationLabel} htmlFor="custom-status-expiration"
                        data-flx="user.custom-status-modal.expiration-label">
                        <Trans>"Clear after"</Trans>
                    </label>
                    <Combobox id="custom-status-expiration" className={styles::expirationSelect} options={options}
                        value={Str::from(expiration.get().as_str())} onChange={choose} disabled={saving}
                        maxMenuHeight={MaxMenuHeight::Px(600.0)}
                        renderOption={move |(option, _): (ComboboxOption, bool)| label_with_time(&option, mounted_at)}
                        renderValue={move |option: ComboboxOption| label_with_time(&option, mounted_at)}
                        data-flx="user.custom-status-modal.custom-status-expiration.expiration-change" />
                </div>
                <Button variant={ButtonVariant::Primary} onClick={save} submitting={saving} fitContainer
                    data-flx="user.custom-status-modal.button.save">
                    <Trans>"Update my status"</Trans>
                </Button>
            </modal::Footer>
        </modal::Root>
    }
}
