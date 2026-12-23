// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/embeds/AltTextBadge.tsx, MatureMediaBlurOverlay.tsx
// and media/GifIndicator.tsx

use super::use_mature_media::MatureMedia;
use crate::place::MESSAGE_MEDIA;
use base::tr;
use state::guild::guild_mature_content_agree::MatureContentGateReason;
use state::slots;
use ui::alt_text_tooltip::AltTextTooltip;
use ui::i18n::Trans;
use ui::{FocusRing, Tooltip, TooltipPosition};
use view::prelude::*;

/// Tells the message whether the description is open.
#[component]
pub fn AltTextBadge(alt_text: Option<Str>) -> Node {
    use css::AltTextBadge as styles;
    let on_popout_toggle = use_context(&MESSAGE_MEDIA).on_popout_toggle;
    let text = alt_text.map(|text| Str::from(text.trim().to_owned())).filter(|text| !text.is_empty());
    text.map(|text| jsx! {
        <div className={styles::wrapper} data-flx="channel.embeds.alt-text-badge.wrapper">
            <AltTextTooltip altText={text.clone()} onPopoutToggle={on_popout_toggle}>
                <FocusRing offset={-2.0}>
                    <button type="button" className={styles::button} aria-label={text} data-flx="channel.embeds.alt-text-badge.button">
                        <Trans>{tr!("ALT")}</Trans>
                    </button>
                </FocusRing>
            </AltTextTooltip>
        </div>
    })
    .into_node()
}

#[component]
pub fn MatureMediaBlurOverlay(mature: MatureMedia) -> Node {
    use css::MatureMediaBlurOverlay as styles;
    if mature.gate_reason == MatureContentGateReason::MatureContentCheckRequired {
        return jsx! {
            <div className={styles::revealOverlay} data-flx="channel.embeds.mature-media-blur-overlay.reveal-overlay">
                <Tooltip text={tr!("Click for details")} position={TooltipPosition::Top}>
                    <button
                        type="button"
                        className={styles::revealButton}
                        onClick={|e: MouseEvent| {
                            e.prevent_default();
                            e.stop_propagation();
                            slots::OPEN_MATURE_MEDIA_GATE_DETAILS.call(());
                        }}
                        data-flx="channel.embeds.mature-media-blur-overlay.reveal-button.open-details"
                    >
                        {tr!("Reveal")}
                    </button>
                </Tooltip>
            </div>
        };
    }
    if !mature.can_reveal {
        return Node::default();
    }
    jsx! {
        <div className={styles::revealOverlay} data-flx="channel.embeds.mature-media-blur-overlay.reveal-overlay--2">
            <Tooltip text={tr!("Click to reveal")} position={TooltipPosition::Top}>
                <button
                    type="button"
                    className={styles::revealButton}
                    onClick={with!((mature) move || mature.reveal.run())}
                    data-flx="channel.embeds.mature-media-blur-overlay.reveal-button"
                >
                    {tr!("Reveal")}
                </button>
            </Tooltip>
        </div>
    }
}

#[component]
pub fn GifIndicator() -> Node {
    jsx! {
        <div className={css::GifIndicator::indicator} aria-hidden="true" data-flx="channel.embeds.media.gif-indicator.indicator">"GIF"</div>
    }
}
