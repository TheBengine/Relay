// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/{VoiceCallLayoutContent.tsx, VoiceCallLayoutPresentationStateMachine.ts}

use super::consolidation::GridEntry;
use super::grid_layout::VoiceGridLayout;
use super::members_row_divider::FocusMembersRowDivider;
use super::tile::{TilePresentation, VoiceParticipantTile};
use super::tracks::{CallTracks, TrackRef};
use crate::state::voice_call_layout::{voice_call_layout, LayoutMode};
use base::{tr, Id};
use css::VoiceCallView as styles;
use icons::{CaretDownIcon, CaretUpIcon, UsersIcon, Weight};
use std::rc::Rc;
use ::state::Channel;
use ui_base::focus_ring::FocusRing;
use ui_base::scroller::{ScrollOverflow, Scroller};
use ui_base::tooltip::Tooltip;
use view::prelude::*;

/// `VoiceCallLayoutPresentationModel`
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Presentation {
    is_grid: bool,
    is_fallback_grid: bool,
    can_show_participants_grid: bool,
    is_participants_expanded: bool,
    shows_members_row: bool,
    shows_members_toggle: bool,
}
#[derive(Clone, Copy, Debug, Default)]
struct PresentationInput {
    is_focus: bool,
    has_focus_main: bool,
    has_secondary: bool,
    compact: bool,
    is_app_fullscreen: bool,
    members_row_visible: bool,
    is_grid_expanded: bool,
}
impl Presentation {
    fn select(input: PresentationInput) -> Self {
        let can_show_participants_grid = input.has_secondary && input.compact && input.is_app_fullscreen;
        let can_render_secondary = can_show_participants_grid || (!input.compact && input.is_app_fullscreen);
        let is_fallback_grid = input.is_focus && !input.has_focus_main && !(input.has_secondary && can_render_secondary);
        let is_focus_layout = input.is_focus && !is_fallback_grid;
        let is_participants_expanded = is_focus_layout && can_show_participants_grid && input.is_grid_expanded;
        let fills_call_area = is_focus_layout && !input.compact;
        Self {
            is_grid: !input.is_focus,
            is_fallback_grid,
            can_show_participants_grid,
            is_participants_expanded,
            shows_members_row: fills_call_area && input.has_secondary && input.members_row_visible,
            shows_members_toggle: fills_call_area && !is_participants_expanded && input.has_secondary,
        }
    }
}

/// The people and screens of a call: all alike, or one large.
#[component]
pub fn VoiceCallLayoutContent(
    channel: Rc<Channel>,
    tracks: Rc<CallTracks>,
    compact: bool,
    is_app_fullscreen: bool,
    on_hidden_count: Option<Callback<usize>>,
    on_expand_user: Callback<Id>,
) -> Node {
    let layout = voice_call_layout();
    let members_row = use_ref(|| None::<HtmlElement>);
    let is_grid_expanded = use_state(|| false);
    let main = tracks.focus_main.clone();
    let secondary: Vec<TrackRef> = tracks
        .carousel
        .iter()
        .filter(|track| main.as_ref().is_none_or(|main| track.key() != main.key()))
        .cloned()
        .collect();
    let members_row_visible = layout.focus_members_row_visible();
    let shown = Presentation::select(PresentationInput {
        is_focus: tracks.layout_mode == LayoutMode::Focus,
        has_focus_main: main.is_some(),
        has_secondary: !secondary.is_empty(),
        compact,
        is_app_fullscreen,
        members_row_visible,
        is_grid_expanded: is_grid_expanded.get(),
    });
    let can_expand = shown.can_show_participants_grid;
    use_effect(can_expand, move || {
        if !can_expand {
            is_grid_expanded.set(false);
        }
    });
    let wrapper = cx![styles::gridLayoutWrapper, compact.then_some(styles::gridLayoutWrapperCompact)];
    if shown.is_grid {
        let grid = jsx! {
            <VoiceGridLayout entries={tracks.grid_entries.clone()} channel={channel.clone()} compact={compact}
                onHiddenCount={on_hidden_count} onExpandUser={on_expand_user} />
        };
        let grid = if tracks.has_screen_share {
            jsx! {
                <div className={styles::screenshareGridLayout}
                    data-flx="voice.voice-call-layout-content.grid-layout-node.screenshare-grid-layout">{grid}</div>
            }
        } else {
            grid
        };
        return jsx! {
            <Scroller key="grid" className={styles::gridLayoutScroller} contentClassName={styles::gridLayoutScrollerContent}
                overflow={ScrollOverflow::Hidden} data-flx="voice.voice-call-layout-content.grid-layout-node.grid-layout-scroller">
                <div className={cx![styles::gridLayoutScrollBody, compact.then_some(styles::gridLayoutScrollBodyCompact)]}
                    data-flx="voice.voice-call-layout-content.grid-layout-node.grid-layout-scroll-body">
                    <div className={wrapper} data-flx="voice.voice-call-layout-content.grid-layout-node.grid-layout-wrapper">{grid}</div>
                </div>
            </Scroller>
        };
    }
    if shown.is_fallback_grid {
        let entries: Vec<GridEntry> = tracks.cameras_shown.iter().map(GridEntry::of_track).collect();
        return jsx! {
            <div key="fallback" className={wrapper} data-flx="voice.voice-call-layout-content.focus-layout-node.grid-layout-wrapper">
                <VoiceGridLayout entries={entries} channel={channel} compact={compact} onExpandUser={on_expand_user} />
            </div>
        };
    }
    let is_expanded = shown.is_participants_expanded;
    let toggle_label = if is_expanded { tr!("Hide participants") } else { tr!("Show participants") };
    let toggle = |flx: &'static str| jsx! {
        <FocusRing offset={-2} className={styles::carouselToggleFocusRing}>
            <Tooltip text={&toggle_label}>
                <button type="button" className={styles::carouselToggle} onClick={move |_: MouseEvent| is_grid_expanded.toggle()}
                    aria-expanded={if is_expanded { "true" } else { "false" }} aria-controls="voice-focus-participants-grid"
                    aria-label={&toggle_label} data-flx={flx}>
                    <UsersIcon weight={Weight::Fill} className={styles::iconMedium}
                        data-flx="voice.voice-call-layout-content.focus-layout-node.icon-medium" />
                </button>
            </Tooltip>
        </FocusRing>
    };
    let secondary_tile = |track: &TrackRef| jsx! {
        <VoiceParticipantTile track={track.clone()} channel={channel.clone()} showFocusIndicator={true}
            presentation={TilePresentation::FocusSecondary} />
    };
    let body = if is_expanded {
        jsx! {
            <div className={styles::focusExpandedScrollBody}
                data-flx="voice.voice-call-layout-content.focus-layout-node.focus-expanded-scroll-body">
                {main.clone().map(|main| jsx! {
                    <div className={styles::focusExpandedMainSection}
                        data-flx="voice.voice-call-layout-content.focus-layout-node.focus-expanded-main-section">
                        <div className={styles::focusExpandedMainGridViewport}
                            data-flx="voice.voice-call-layout-content.focus-layout-node.focus-expanded-main-grid-viewport">
                            <VoiceGridLayout entries={vec![GridEntry::of_track(&main)]} channel={channel.clone()} isFocusMain={true}
                                pinnedIdentity={tracks.pinned_identity.clone()} onExpandUser={on_expand_user} />
                        </div>
                    </div>
                })}
                <div className={styles::focusExpandedToggleRow}
                    data-flx="voice.voice-call-layout-content.focus-layout-node.focus-expanded-toggle-row">
                    {toggle("voice.voice-call-layout-content.focus-layout-node.carousel-toggle.toggle-participants-grid.button")}
                </div>
                <div id="voice-focus-participants-grid" className={styles::focusMiniGridSection}
                    data-flx="voice.voice-call-layout-content.focus-layout-node.voice-focus-participants-grid">
                    <div className={styles::focusMiniGrid} data-flx="voice.voice-call-layout-content.focus-layout-node.focus-mini-grid">
                        {secondary.iter().map(|track| jsx! {
                            <div key={track.key()} className={styles::focusMiniGridTile}
                                data-flx="voice.voice-call-layout-content.focus-layout-node.focus-mini-grid-tile">{secondary_tile(track)}</div>
                        }).collect::<Vec<Node>>()}
                    </div>
                </div>
            </div>
        }
    } else {
        jsx! {
            <div className={styles::focusLayoutScrollBody}
                data-flx="voice.voice-call-layout-content.focus-layout-node.focus-layout-scroll-body">
                <div className={styles::focusLayoutMainWrapper}
                    data-flx="voice.voice-call-layout-content.focus-layout-node.focus-layout-main-wrapper">
                    {main.map(|main| {
                        let is_pinned = tracks.pinned_identity.as_ref() == Some(&main.participant.identity);
                        jsx! {
                            <div className={styles::focusLayoutMain}
                                style={style! { "--focus-main-aspect-ratio-value" => (16.0 / 9.0).to_string() }}
                                data-flx="voice.voice-call-layout-content.focus-layout-node.focus-layout-main">
                                <VoiceParticipantTile track={main} channel={channel.clone()} isPinned={is_pinned}
                                    presentation={TilePresentation::FocusMain} />
                            </div>
                        }
                    })}
                </div>
                {can_expand.then(|| jsx! {
                    <div className={styles::carouselToggleWrap}
                        data-flx="voice.voice-call-layout-content.focus-layout-node.carousel-toggle-wrap">
                        {toggle("voice.voice-call-layout-content.focus-layout-node.carousel-toggle.toggle-participants-grid.button--2")}
                    </div>
                })}
            </div>
        }
    };
    let focus_style = if compact {
        style! {
            "--content-padding" => "0.5rem",
            "--focus-mini-tile-max-width" => "212px",
            "--focus-mini-grid-gap" => "0.5rem",
        }
    } else {
        style! { "--voice-focus-members-row-user-height" => layout.focus_members_row_height().map(px) }
    };
    let members_label = if members_row_visible { tr!("Hide members") } else { tr!("Show members") };
    jsx! {
        <div key="focus" className={cx![
                styles::focusLayoutContent,
                (!compact).then_some(styles::focusLayoutContentFullscreen),
                shown.shows_members_row.then_some(styles::focusLayoutContentFullscreenMembersVisible),
                compact.then_some(styles::focusLayoutContentCompact),
                (!is_expanded).then_some(styles::focusLayoutContentNoParticipants),
                is_expanded.then_some(styles::focusLayoutParticipantsExpanded),
            ]}
            style={focus_style} data-flx="voice.voice-call-layout-content.focus-layout-node.focus-layout">
            <Scroller key="voice-call-focus-layout-scroller" className={styles::focusLayoutScroller}
                contentClassName={styles::focusLayoutScrollerContent}
                overflow={if is_expanded { ScrollOverflow::Auto } else { ScrollOverflow::Hidden }}
                data-flx="voice.voice-call-layout-content.focus-layout-node.focus-layout-scroller">
                {body}
            </Scroller>
            {(shown.shows_members_row && !is_expanded).then(|| jsx! {
                <div ref={members_row} className={styles::focusLayoutMembersRow}
                    data-flx="voice.voice-call-layout-content.focus-layout-node.members-row">
                    <div className={styles::focusLayoutMembersRowInner}
                        data-flx="voice.voice-call-layout-content.focus-layout-node.members-row-inner">
                        {secondary.iter().map(|track| jsx! {
                            <div key={track.key()} className={styles::focusLayoutMembersRowTile}
                                data-flx="voice.voice-call-layout-content.focus-layout-node.members-row-tile">{secondary_tile(track)}</div>
                        }).collect::<Vec<Node>>()}
                    </div>
                </div>
            })}
            {(shown.shows_members_row && !is_expanded).then(|| jsx! { <FocusMembersRowDivider row={members_row} /> })}
            {shown.shows_members_toggle.then(|| jsx! {
                <div className={styles::focusMembersToggleWrap}
                    data-flx="voice.voice-call-layout-content.focus-layout-node.members-toggle-wrap">
                    <FocusRing offset={-2} className={styles::focusMembersToggleFocusRing}>
                        <Tooltip text={&members_label}>
                            <button type="button" className={styles::focusMembersToggle}
                                onClick={|_: MouseEvent| voice_call_layout().toggle_focus_members_row_visible()}
                                aria-expanded={if members_row_visible { "true" } else { "false" }} aria-label={&members_label}
                                data-flx="voice.voice-call-layout-content.focus-layout-node.members-toggle-button">
                                <UsersIcon weight={Weight::Fill} className={styles::focusMembersToggleIcon}
                                    data-flx="voice.voice-call-layout-content.focus-layout-node.members-toggle-users-icon" />
                                {if members_row_visible {
                                    jsx! { <CaretDownIcon weight={Weight::Bold} className={styles::focusMembersToggleIcon}
                                        data-flx="voice.voice-call-layout-content.focus-layout-node.members-toggle-caret-down" /> }
                                } else {
                                    jsx! { <CaretUpIcon weight={Weight::Bold} className={styles::focusMembersToggleIcon}
                                        data-flx="voice.voice-call-layout-content.focus-layout-node.members-toggle-caret-up" /> }
                                }}
                            </button>
                        </Tooltip>
                    </FocusRing>
                </div>
            })}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn people_stand_below_the_large_picture_where_there_is_room() {
        let input = PresentationInput {
            is_focus: true,
            has_focus_main: true,
            has_secondary: true,
            members_row_visible: true,
            is_grid_expanded: true,
            ..Default::default()
        };
        let shown = Presentation::select(input);
        assert!(shown.shows_members_row && shown.shows_members_toggle && !shown.is_participants_expanded);
        let shown = Presentation::select(PresentationInput { compact: true, ..input });
        assert!(!shown.shows_members_row && !shown.can_show_participants_grid);
        let shown = Presentation::select(PresentationInput { compact: true, is_app_fullscreen: true, ..input });
        assert!(shown.is_participants_expanded && !shown.shows_members_toggle);
        let without = PresentationInput { has_focus_main: false, ..input };
        assert!(Presentation::select(without).is_fallback_grid);
        assert!(!Presentation::select(PresentationInput { is_app_fullscreen: true, ..without }).is_fallback_grid);
        assert!(Presentation::select(PresentationInput { is_focus: false, ..without }).is_grid);
    }
}
