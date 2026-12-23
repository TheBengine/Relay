// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/components/ExpressionInfoCard.tsx

use base::constants::guild_constants::guild_features::DISCOVERABLE;
use base::{tr, Id};
use css::ExpressionInfoCard as styles;
use shared::confirm_modal::{ConfirmModal, Work};
use shared::controls::GuildBadge;
use shared::guild_icon::GuildIcon;
use state::expressions::expression_metadata_commands::ExpressionKind;
use state::expressions::expression_permission_utils::has_global_expressions_enabled;
use state::expressions::expression_source::ExpressionSourceState;
use state::expressions::expression_source_commands::ExpressionSourceGuild;
use state::guild::discovery_join_commands::join_discovery_guild;
use state::navigation::navigation_commands::select_guild;
use state::{expression_source, guild_list, guilds, runtime_config};
use std::rc::Rc;
use ui::commands::modal_commands;
use ui_base::focus_ring::{FocusRing, Offset};
use view::prelude::*;

const GUILD_ICON_SIZE_PX: f64 = 40.0;
const JOIN_CONFIRM_GUILD_ICON_SIZE_PX: f64 = 80.0;

/// What the card is about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum About {
    DefaultEmoji,
    /// With the community, where it is known.
    Custom(ExpressionKind, Id, Option<Id>),
}

fn source_label(kind: ExpressionKind) -> Str {
    match kind {
        ExpressionKind::Emoji => tr!("This emoji is from"),
        ExpressionKind::Sticker => tr!("This sticker is from"),
    }
}

/// Its community, and whether that is known only from the server.
fn use_expression_source_guild(about: About) -> (ExpressionSourceState, bool) {
    let local = match about {
        About::Custom(_, _, Some(guild_id)) => guilds().get_guild(guild_id),
        _ => None,
    };
    let asked = match about {
        About::Custom(kind, id, _) if local.is_none() => Some((kind, id)),
        _ => None,
    };
    let source = asked.map(|(kind, id)| expression_source().get_source(kind, id));
    let to_fetch = asked.filter(|_| source == Some(ExpressionSourceState::Idle));
    use_effect(to_fetch.map(|(kind, id)| (kind == ExpressionKind::Emoji, id)), move || {
        if let Some((kind, id)) = to_fetch {
            view::spawn(async move { expression_source().fetch_source(kind, id).await });
        }
    });
    match local {
        Some(guild) => {
            let features = guild.features.iter().cloned().collect();
            let known =
                ExpressionSourceGuild { id: guild.id, name: guild.name.clone(), icon: guild.icon.clone(), features };
            (ExpressionSourceState::Available(Rc::new(known)), false)
        }
        None => (source.unwrap_or_default(), asked.is_some()),
    }
}

#[component]
fn ExpressionJoinConfirmation(kind: ExpressionKind, guild: Rc<ExpressionSourceGuild>, expression_name: Str) -> Node {
    let reason = match kind {
        ExpressionKind::Emoji => tr!(
            "{expressionName} is a custom emoji from this community. Members can use it here.",
            expressionName = expression_name
        ),
        ExpressionKind::Sticker => tr!(
            "{expressionName} is a custom sticker from this community. Members can use it here.",
            expressionName = expression_name
        ),
    };
    jsx! {
        <div className={styles::joinConfirm} data-flx="expressions.expression-info-card.join-confirmation.join-confirm">
            <GuildIcon id={guild.id} name={guild.name.clone()} icon={guild.icon.clone()} sizePx={JOIN_CONFIRM_GUILD_ICON_SIZE_PX} />
            <div className={styles::joinConfirmHeading}
                data-flx="expressions.expression-info-card.join-confirmation.join-confirm-heading">
                <span className={styles::joinConfirmNameRow}
                    data-flx="expressions.expression-info-card.join-confirmation.join-confirm-name-row">
                    <span className={styles::joinConfirmName}
                        data-flx="expressions.expression-info-card.join-confirmation.join-confirm-name">{guild.name.clone()}</span>
                    <GuildBadge features={Rc::from(guild.features.clone())} />
                </span>
                <span className={styles::joinConfirmSubtitle}
                    data-flx="expressions.expression-info-card.join-confirmation.join-confirm-subtitle">
                    {tr!("Listed in Explore")}
                </span>
            </div>
            <div className={styles::joinConfirmText}
                data-flx="expressions.expression-info-card.join-confirmation.join-confirm-text">
                <span data-flx="expressions.expression-info-card.join-confirmation.join-confirm-reason">{reason}</span>
                <span className={styles::joinConfirmQuestion}
                    data-flx="expressions.expression-info-card.join-confirmation.join-confirm-question">
                    {tr!("Do you want to join {communityName}?", communityName = guild.name.clone())}
                </span>
            </div>
        </div>
    }
}

fn open_join(kind: ExpressionKind, guild: Rc<ExpressionSourceGuild>, expression_name: Str) {
    let key = format!("expression-source-guild-join-{}", guild.id);
    let shown = modal_commands::modal(with!((key) move || {
        let (id, key) = (guild.id, key.clone());
        let join = move |_: bool| -> Option<Work> {
            let key = key.clone();
            Some(Box::pin(async move {
                if join_discovery_guild(id, None).await {
                    modal_commands::pop_with_key(&key);
                }
                false
            }))
        };
        jsx! {
            <ConfirmModal title={tr!("Join community")} primaryText={tr!("Join community")} disableAutoDismiss onPrimary={join}
                description={jsx! {
                    <ExpressionJoinConfirmation kind={kind} guild={guild.clone()} expressionName={expression_name.clone()} />
                }} />
        }
    }));
    modal_commands::push_with_key(shown, key);
}

#[component]
fn ExpressionSourceGuildRow(
    kind: ExpressionKind,
    guild: Rc<ExpressionSourceGuild>,
    expression_name: Str,
    is_member: bool,
    on_close: Option<Callback>,
) -> Node {
    let is_discoverable =
        guild.features.iter().any(|feature| *feature == *DISCOVERABLE) && runtime_config().discovery_available();
    let subtitle = if is_discoverable { tr!("Listed in Explore") } else { tr!("Invite-only community") };
    let body = jsx! {
        <>
            <GuildIcon id={guild.id} name={guild.name.clone()} icon={guild.icon.clone()} sizePx={GUILD_ICON_SIZE_PX} />
            <span className={styles::guildInfo} data-flx="expressions.expression-info-card.source-guild-row.guild-info">
                <span className={styles::guildNameRow}
                    data-flx="expressions.expression-info-card.source-guild-row.guild-name-row">
                    <span className={styles::guildName}
                        data-flx="expressions.expression-info-card.source-guild-row.guild-name">{guild.name.clone()}</span>
                    <GuildBadge features={Rc::from(guild.features.clone())} onLightSurface />
                </span>
                <span className={styles::guildSubtitle}
                    data-flx="expressions.expression-info-card.source-guild-row.guild-subtitle">{subtitle}</span>
            </span>
        </>
    };
    let name = guild.name.clone();
    let row = if is_member || is_discoverable {
        let label = if is_member {
            tr!("Go to {communityName}", communityName = name)
        } else {
            tr!("Join {communityName}", communityName = name)
        };
        let activate = move || {
            if is_member {
                select_guild(guild.id, None, Default::default());
            }
            if let Some(on_close) = &on_close {
                on_close.run();
            }
            if !is_member {
                open_join(kind, guild.clone(), expression_name.clone());
            }
        };
        jsx! {
            <FocusRing offset={Offset::all(-2.0)}>
                <button type="button" className={cx![styles::guildRow, styles::guildRowButton]} aria-label={label}
                    onClick={activate} data-flx="expressions.expression-info-card.source-guild-row.guild-row.activate">
                    {body}
                </button>
            </FocusRing>
        }
    } else {
        jsx! {
            <div className={styles::guildRow} data-flx="expressions.expression-info-card.source-guild-row.guild-row">{body}</div>
        }
    };
    jsx! {
        <div className={styles::guildSection} data-flx="expressions.expression-info-card.source-guild-row.guild-section">
            <span className={styles::guildLabel} data-flx="expressions.expression-info-card.source-guild-row.guild-label">
                {source_label(kind)}
            </span>
            {row}
        </div>
    }
}

fn unavailable(kind: ExpressionKind) -> Node {
    jsx! {
        <div className={styles::guildSection}
            data-flx="expressions.expression-info-card.source-guild-unavailable.guild-section">
            <span className={styles::guildLabel}
                data-flx="expressions.expression-info-card.source-guild-unavailable.guild-label">{source_label(kind)}</span>
            <span className={cx![styles::guildRow, styles::guildRowUnavailable]}
                data-flx="expressions.expression-info-card.source-guild-unavailable.guild-row">
                <span className={styles::guildUnavailableText}
                    data-flx="expressions.expression-info-card.source-guild-unavailable.guild-unavailable-text">
                    {tr!("A community that is either invite-only or unavailable.")}
                </span>
            </span>
        </div>
    }
}

/// While the server is asked.
fn placeholder() -> Node {
    jsx! {
        <div className={cx![styles::guildSection, styles::guildSectionPlaceholder]} aria-hidden="true"
            data-flx="expressions.expression-info-card.source-guild-placeholder.guild-section">
            <span className={styles::guildLabel}
                data-flx="expressions.expression-info-card.source-guild-placeholder.guild-label">"\u{a0}"</span>
            <span className={styles::guildRow} data-flx="expressions.expression-info-card.source-guild-placeholder.guild-row">
                <span className={styles::guildIconPlaceholder}
                    data-flx="expressions.expression-info-card.source-guild-placeholder.guild-icon-placeholder" />
            </span>
        </div>
    }
}

fn describe(kind: Option<ExpressionKind>, is_member: bool) -> Str {
    let product_name = runtime_config().product_name();
    let Some(kind) = kind else {
        return tr!("A default emoji. You can use it anywhere on {productName}.", productName = product_name);
    };
    match (kind, is_member, has_global_expressions_enabled()) {
        (ExpressionKind::Emoji, false, _) => tr!("This is a custom emoji from a community."),
        (ExpressionKind::Sticker, false, _) => tr!("This is a custom sticker from a community."),
        (ExpressionKind::Emoji, true, true) => tr!(
            "A custom emoji from this community. You can use it anywhere on {productName}.",
            productName = product_name
        ),
        (ExpressionKind::Sticker, true, true) => tr!(
            "A custom sticker from this community. You can use it anywhere on {productName}.",
            productName = product_name
        ),
        (ExpressionKind::Emoji, true, false) => {
            tr!("A custom emoji from this community. You can use it in this community.")
        }
        (ExpressionKind::Sticker, true, false) => {
            tr!("A custom sticker from this community. You can use it in this community.")
        }
    }
}

#[component]
pub fn ExpressionInfoCard(
    about: About,
    display_name: Str,
    preview_url: Option<Str>,
    on_close: Option<Callback>,
) -> Node {
    let (source, is_remote) = use_expression_source_guild(about);
    let kind = if let About::Custom(kind, ..) = about { Some(kind) } else { None };
    let is_member = matches!(&source, ExpressionSourceState::Available(guild)
        if guild_list().guilds().iter().any(|own| own.id == guild.id));
    let below = kind.map(|kind| match source {
        ExpressionSourceState::Available(guild) => jsx! {
            <ExpressionSourceGuildRow kind={kind} guild={guild} expressionName={display_name.clone()} isMember={is_member}
                onClose={on_close} />
        },
        ExpressionSourceState::Unavailable => unavailable(kind),
        _ if is_remote => placeholder(),
        _ => Node::Empty,
    });
    jsx! {
        <div className={styles::card} data-flx="expressions.expression-info-card.card">
            <div className={styles::summarySection} data-flx="expressions.expression-info-card.summary-section">
                {preview_url.filter(|url| !url.is_empty()).map(|url| jsx! {
                    <img src={url} alt="" draggable={false} className={styles::preview}
                        data-flx="expressions.expression-info-card.preview" />
                })}
                <div className={styles::summaryText} data-flx="expressions.expression-info-card.summary-text">
                    <span className={styles::name} data-flx="expressions.expression-info-card.name">{display_name}</span>
                    <span className={styles::description} data-flx="expressions.expression-info-card.description">
                        {describe(kind, is_member)}
                    </span>
                </div>
            </div>
            {below}
        </div>
    }
}
