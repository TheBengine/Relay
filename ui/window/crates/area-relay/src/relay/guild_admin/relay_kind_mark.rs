// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/guild_admin/RelayKindMark.tsx

//! Whether a community is end-to-end encrypted or open, where a member decides what to write or whom to invite.

use base::Id;
use icons::{LockSimpleIcon, LockSimpleOpenIcon, Weight};
use state::relay::relay_guild_admin::{relay_kind, RelayKind};
use ui_base::tooltip::{Tooltip, TooltipMaxWidth, TooltipPosition};
use view::prelude::*;

fn color(kind: RelayKind) -> &'static str {
    match kind {
        RelayKind::Encrypted => "var(--status-online, #23a55a)",
        RelayKind::Open => "var(--status-danger, #f23f43)",
    }
}
fn word(kind: RelayKind) -> &'static str {
    match kind {
        RelayKind::Encrypted => "encrypted",
        RelayKind::Open => "open",
    }
}
fn icon(kind: RelayKind, size: u32) -> Node {
    match kind {
        RelayKind::Encrypted => jsx! { <LockSimpleIcon size={size} weight={Weight::Bold} aria-hidden="true" /> },
        RelayKind::Open => jsx! { <LockSimpleOpenIcon size={size} weight={Weight::Bold} aria-hidden="true" /> },
    }
}

/// A small lock before the community's name; the tooltip says what it means.
#[component]
pub fn RelayKindMark(guild: Id, size: u32) -> Node {
    let Some(kind) = relay_kind(guild) else { return Node::Empty };
    let style = style! {
        "display" => "inline-flex", "flex" => "none", "align-items" => "center", "margin-right" => "6px", "color" => color(kind),
    };
    jsx! {
        <Tooltip text={format!("{}. {}", kind.label(), kind.about())} position={TooltipPosition::Bottom} maxWidth={TooltipMaxWidth::Xl}>
            <span role="img" aria-label={kind.label()} data-flx={format!("relay.guild-admin.kind-mark.{}", word(kind))} style={style}>
                {icon(kind, size)}
            </span>
        </Tooltip>
    }
}

/// The same in words, for settings and the invite window; `side` is `margin-top` or `margin-bottom`.
#[component]
pub fn RelayKindNotice(guild: Id, side: &'static str, margin: u32) -> Node {
    let Some(kind) = relay_kind(guild) else { return Node::Empty };
    let mut style = style! {
        "display" => "flex", "gap" => "10px", "align-items" => "flex-start", "padding" => "10px 12px", "border-radius" => "8px",
        "border" => format!("1px solid {}", color(kind)), "background" => "var(--background-secondary, transparent)",
    };
    style = style.with(side, format!("{margin}px"));
    let words = style! { "display" => "flex", "flex-direction" => "column", "gap" => "2px", "min-width" => "0" };
    let about = style! { "color" => "var(--text-secondary)", "font-size" => "0.875rem", "line-height" => "1.4" };
    jsx! {
        <div data-flx={format!("relay.guild-admin.kind-notice.{}", word(kind))} style={style}>
            <span style={style! { "color" => color(kind), "display" => "inline-flex", "padding-top" => "2px" }}>{icon(kind, 18)}</span>
            <div style={words}>
                <strong style={style! { "color" => "var(--text-primary)" }}>{kind.label()}</strong>
                <span style={about}>{kind.about()}</span>
            </div>
        </div>
    }
}
