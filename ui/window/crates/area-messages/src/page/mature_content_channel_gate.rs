// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/MatureContentChannelGate.tsx

use base::{texts, tr, Id};
use css::MatureContentChannelGate as styles;
use state::messaging::content_warning_utils::get_default_content_warning_text;
use state::guild::guild_mature_content_agree::{AgreementScope, MatureContentGateReason, ResolvedGateContext};
use state::guild_mature_content_agree;
use ui::button::{Button, ButtonVariant};
use ui::Trans;
use view::prelude::*;

pub(crate) fn agree(scope: AgreementScope, resolved: &ResolvedGateContext, channel: Option<Id>) {
    let agreed = guild_mature_content_agree();
    match (scope, resolved.guild_id, resolved.scope_id.or(resolved.category_id)) {
        (AgreementScope::Guild, Some(guild), _) => agreed.agree_to_guild(guild),
        (AgreementScope::Category, _, Some(category)) => agreed.agree_to_category(category),
        _ => {
            if let Some(channel) = resolved.scope_id.or(channel) {
                agreed.agree_to_channel(channel);
            }
        }
    }
}

/// `data-flx` numbers its titles and descriptions; `button`: what it says, and the end of its name.
fn content(title: (Node, u8), description: (Node, u8), button: Node) -> Node {
    let name = |kind, number| format!("channel.mature-content-channel-gate.render-content.{kind}--{number}");
    jsx! { <>
        <h2 className={styles::title} data-flx={name("title", title.1)}>{title.0}</h2>
        <p className={styles::description} data-flx={name("description", description.1)}>{description.0}</p>
        {button}
    </> }
}

#[component]
pub fn MatureContentChannelGate(
    channel_id: Option<Id>,
    guild_id: Option<Id>,
    reason: MatureContentGateReason,
    /// Otherwise what the settings of the channel say.
    scope: Option<AgreementScope>,
) -> Node {
    let resolved = guild_mature_content_agree().get_resolved_context(channel_id, guild_id);
    let scope = scope.unwrap_or(resolved.scope);
    let custom_warning = resolved.effective_warning_text.clone().filter(|text| !text.is_empty());
    let is_mature = resolved.effective_mature_content;
    let proceed = move || agree(scope, &resolved, channel_id);
    let shown = if reason == MatureContentGateReason::MatureContentCheckRequired {
        // Relay has no help pages, so there is no "Learn more".
        let (title, text, number) = match scope {
            AgreementScope::Guild => (tr!("Mature community"), tr!("This mature community is not available to your account."), 2),
            AgreementScope::Category => (tr!("Mature category"), tr!("This mature category is not available to your account."), 3),
            AgreementScope::Channel => (tr!("Mature channel"), tr!("This mature channel is not available to your account."), 4),
        };
        content((jsx! { <Trans>{title}</Trans> }, number), (text.into_node(), number + 1), Node::Empty)
    } else if !is_mature {
        let title = match scope {
            AgreementScope::Guild => tr!("Community content warning"),
            AgreementScope::Category => tr!("Category content warning"),
            AgreementScope::Channel => tr!("Channel content warning"),
        };
        let text = custom_warning.unwrap_or_else(get_default_content_warning_text);
        let button = jsx! {
            <Button onClick={proceed} variant={ButtonVariant::Primary} data-flx="channel.mature-content-channel-gate.render-content.button.proceed">
                <Trans>{tr!("I understand")}</Trans>
            </Button>
        };
        content((jsx! { <Trans>{title}</Trans> }, 5), (text.into_node(), 6), button)
    } else {
        let (text, number) = match scope {
            AgreementScope::Guild => (tr!("This community is marked for mature content and may contain material that may be inappropriate for some users."), 6),
            AgreementScope::Category => (tr!("This category is marked for mature content and may contain material that may be inappropriate for some users."), 7),
            AgreementScope::Channel => (tr!("This channel is marked for mature content and may contain material that may be inappropriate for some users."), 8),
        };
        let text = match custom_warning {
            Some(own) => own.into_node(),
            None => jsx! { <Trans>{text}</Trans> },
        };
        let button = jsx! {
            <Button onClick={proceed} variant={ButtonVariant::Danger}
                data-flx={format!("channel.mature-content-channel-gate.render-content.button.proceed--{}", number - 4)}>
                {tr!(texts::PROCEED)}
            </Button>
        };
        content((tr!(texts::MATURE_CONTENT).into_node(), number), (text, number + 1), button)
    };
    jsx! {
        <div className={styles::container} data-flx="channel.mature-content-channel-gate.container">
            <div className={styles::content} data-flx="channel.mature-content-channel-gate.content">{shown}</div>
        </div>
    }
}
