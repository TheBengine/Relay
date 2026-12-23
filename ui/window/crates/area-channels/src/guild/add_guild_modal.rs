// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/modals/AddGuildModal.tsx and add_guild_modal/LandingView.tsx.
// Its other pages make and join communities of Fluxer's servers; Relay's own flows stand in their place

use base::tr;
use css::AddGuildModal as styles;
use icons::{HouseIcon, Icon, IconRef, LinkIcon};
use state::slots;
use ui::commands::modal_commands;
use ui::dialogs::{modal, ModalSize};
use ui::i18n::Trans;
use ui::stepped_carousel::SteppedCarousel;
use ui_base::theme::rem_from_px;
use view::prelude::*;

const LANDING: &str = "landing";

fn open_relay_flow(kind: &'static str) {
    modal_commands::pop();
    slots::OPEN_RELAY_FLOW.call((kind, Default::default()));
}

#[component]
fn ActionButton(flow: &'static str, icon: IconRef, #[default("fill")] weight: &'static str, icon_flx: &'static str, label: Str) -> Node {
    jsx! {
        <button type="button" onClick={move || open_relay_flow(flow)} className={styles::actionButton}
            data-flx="guild.add-guild-modal.action-button.action-button.click">
            <span className={styles::actionIcon} data-flx="guild.add-guild-modal.action-button.action-icon">
                <Icon icon={icon} size={rem_from_px(24.0)} weight={weight} data-flx={icon_flx} />
            </span>
            <span className={styles::actionLabel} data-flx="guild.add-guild-modal.action-button.action-label">{label}</span>
        </button>
    }
}

#[component]
fn AddGuildModal() -> Node {
    if state::runtime_config().single_community_enabled() {
        return Node::Empty;
    }
    let steps = [LANDING, "create_guild", "join_guild", "import_template"].map(Str::from).to_vec();
    jsx! {
        <modal::Root size={ModalSize::Small} centered data-flx="guild.add-guild-modal.modal-root">
            <modal::Header title={tr!("Add a community")} data-flx="guild.add-guild-modal.modal-header" />
            <modal::Content contentClassName={styles::content} data-flx="guild.add-guild-modal.modal-content">
                <SteppedCarousel step={LANDING} steps={steps} focusOnStepChange data-flx="guild.add-guild-modal.stepped-carousel">
                    <div className={styles::landingContainer} data-flx="guild.add-guild-modal.landing-view.landing-container">
                        <modal::Description data-flx="guild.add-guild-modal.landing-view.modal-description">
                            <Trans>{tr!("Create a new community or join an existing one.")}</Trans>
                        </modal::Description>
                        <div className={styles::actionButtonsGroup} data-flx="guild.add-guild-modal.landing-view.action-buttons-group">
                            <div className={styles::actionButtons} data-flx="guild.add-guild-modal.landing-view.action-buttons">
                                <ActionButton flow="host_setup" icon={HouseIcon::ICON} icon_flx="guild.add-guild-modal.landing-view.house-icon"
                                    label={tr!("Create community")} />
                                <ActionButton flow="join" icon={LinkIcon::ICON} weight="bold"
                                    icon_flx="guild.add-guild-modal.landing-view.link-icon" label={tr!("Join community")} />
                            </div>
                        </div>
                    </div>
                </SteppedCarousel>
            </modal::Content>
        </modal::Root>
    }
}

pub fn open(_: ()) {
    modal_commands::push(|| jsx! { <AddGuildModal /> });
}
