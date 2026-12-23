// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/MentionEveryonePopout.tsx

use base::tr;
use css::MentionEveryonePopout as styles;
use icons::WarningIcon;
use state::messaging::mention_confirmation_state_machine::MentionType;
use ui::i18n::Trans;
use ui::utils::ime_composition_utils::is_ime_composing;
use ui::utils::platform_helpers::is_apple_platform;
use ui_base::theme::rem_from_px;
use view::prelude::*;

fn mention_title(mention_type: MentionType, role_name: Option<&Str>) -> Node {
    let mention = match mention_type {
        MentionType::Role => match role_name {
            None => return tr!("Mention this role?").into_node(),
            Some(role) => role.clone(),
        },
        other => other.as_str().into(),
    };
    jsx! { <Trans>{tr!("Mention {mention}?", mention)}</Trans> }
}

fn strong(count: Str) -> Node {
    jsx! { <strong data-flx="channel.mention-everyone-popout.get-mention-description.strong"><Trans>{count}</Trans></strong> }
}

fn mention_description(mention_type: MentionType, member_count: u32, role_name: Option<Str>) -> Node {
    let members = tr!("{count, plural, one {# member} other {# members}}", count = member_count);
    match (mention_type, role_name) {
        (MentionType::Role, None) => jsx! {
            <>
                <Trans>"This will notify "</Trans>{strong(members)}
                <Trans>" with this role in this channel. Are you sure you want to do this?"</Trans>
            </>
        },
        (MentionType::Role, Some(role)) => jsx! {
            <>
                <Trans>"This will notify "</Trans>{strong(members)}<Trans>" with the "</Trans>
                <span className={styles::roleName} data-flx="channel.mention-everyone-popout.get-mention-description.role-name">
                    <Trans>{role}</Trans>
                </span>
                <Trans>" role in this channel. Are you sure you want to do this?"</Trans>
            </>
        },
        (MentionType::Everyone, _) => jsx! {
            <>
                <Trans>"This will notify "</Trans>{strong(members)}
                <Trans>" in this channel. Are you sure you want to do this?"</Trans>
            </>
        },
        (MentionType::Here, _) => jsx! {
            <>
                <Trans>"This will notify up to "</Trans>
                {strong(tr!("{count, plural, one {# online member} other {# online members}}", count = member_count))}
                <Trans>" in this channel. Are you sure you want to do this?"</Trans>
            </>
        },
    }
}

/// Asks before a message that tells many people. Enter and Escape answer, wherever the focus is.
#[component]
pub fn MentionEveryonePopout(
    mention_type: MentionType,
    member_count: u32,
    role_name: Option<Str>,
    on_confirm: Callback,
    on_cancel: Callback,
) -> Node {
    let key_down = use_latest(move |event: web::KeyboardEvent| {
        let answer = match event.key().as_str() {
            "Escape" => &on_cancel,
            "Enter" if !is_ime_composing(&event) => &on_confirm,
            _ => return,
        };
        event.prevent_default();
        event.stop_immediate_propagation();
        answer.run();
    });
    use_effect((), move || {
        let capture = Listen { capture: true, ..Default::default() };
        Listener::with(&dom::document(), "keydown", capture, move |event: web::KeyboardEvent| key_down.call(event))
    });
    let enter = if is_apple_platform() { "↵".into() } else { tr!("Enter") };
    let keybind = |key: Str, label: Str| jsx! {
        <div className={styles::keybind} data-flx="channel.mention-everyone-popout.keybind">
            <kbd className={styles::keybindHint} data-flx="channel.mention-everyone-popout.keybind-hint">{key}</kbd>
            <span data-flx="channel.mention-everyone-popout.span"><Trans>{label}</Trans></span>
        </div>
    };
    jsx! {
        <div className={styles::container} role="dialog" aria-modal="true" data-flx="channel.mention-everyone-popout.container">
            <div className={styles::header} data-flx="channel.mention-everyone-popout.header">
                <WarningIcon size={rem_from_px(20)} weight="fill" className={styles::warningIcon}
                    data-flx="channel.mention-everyone-popout.warning-icon" />
                <span className={styles::title} data-flx="channel.mention-everyone-popout.title">
                    {mention_title(mention_type, role_name.as_ref())}
                </span>
            </div>
            <p className={styles::description} data-flx="channel.mention-everyone-popout.description">
                {mention_description(mention_type, member_count, role_name)}
            </p>
            <div className={styles::keybinds} data-flx="channel.mention-everyone-popout.keybinds">
                {keybind(tr!("Esc"), tr!("Cancel"))}
                {keybind(enter, tr!("Confirm"))}
            </div>
        </div>
    }
}
