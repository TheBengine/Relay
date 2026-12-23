// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/VoiceGridLayout.tsx

use super::consolidation::GridEntry;
use super::grid_metrics::{packed_layout, row_count};
use super::tile::{TileGroup, VoiceParticipantTile};
use base::Id;
use css::VoiceGridLayout as styles;
use std::rc::Rc;
use ::state::Channel;
use view::prelude::*;

fn size_of(element: &HtmlElement) -> (f64, f64) {
    (f64::from(element.client_width()), f64::from(element.client_height()))
}

/// The tiles beside and below one another, as large as they can be.
#[component]
pub fn VoiceGridLayout(
    entries: Vec<GridEntry>,
    channel: Rc<Channel>,
    compact: bool,
    is_focus_main: bool,
    pinned_identity: Option<Str>,
    /// How many tiles do not fit.
    on_hidden_count: Option<Callback<usize>>,
    on_expand_user: Callback<Id>,
) -> Node {
    let viewport = use_ref(|| None::<HtmlElement>);
    let size = use_state(|| None::<(f64, f64)>);
    use_layout_effect((), move || {
        let element = viewport.get()?;
        size.set(Some(size_of(&element)));
        Some(ResizeWatch::new(&[&element], move |entries| {
            if let Some(entry) = entries.first() {
                let rect = entry.content_rect();
                size.set(Some((rect.width().round().max(0.0), rect.height().round().max(0.0))));
            }
        }))
    });
    let packed = size
        .get()
        .filter(|(width, height)| *width > 0.0 && *height > 0.0)
        .map(|size| packed_layout(entries.len(), size, compact));
    let visible = packed.map_or(entries.len(), |packed| packed.visible_tile_count).min(entries.len());
    let hidden = entries.len() - visible;
    use_effect((hidden, on_hidden_count.is_some()), move || {
        if let Some(on_hidden_count) = &on_hidden_count {
            on_hidden_count.call(hidden);
        }
    });
    let grid_style = style! {
        "--voice-grid-rows-1" => row_count(visible, 1).to_string(),
        "--voice-grid-rows-2" => row_count(visible, 2).to_string(),
        "--voice-grid-rows-3" => row_count(visible, 3).to_string(),
        "--voice-grid-rows-4" => row_count(visible, 4).to_string(),
        "--voice-grid-columns" => packed.map(|packed| packed.columns.to_string()),
        "--voice-grid-rows" => packed.map(|packed| packed.rows.to_string()),
    };
    let tiles: Vec<Node> = entries.iter().take(visible).map(|entry| {
        let user = entry.user;
        let group = TileGroup {
            hidden_connection_count: entry.hidden_connection_count,
            device_connection_count: entry.device_connection_count,
            is_expanded: entry.is_device_group_expanded,
            is_primary: entry.is_device_group_primary,
            on_expand: Callback::new(with!((on_expand_user) move |()| {
                if let Some(user) = user {
                    on_expand_user.call(user);
                }
            })),
        };
        let is_pinned = is_focus_main && pinned_identity.as_ref() == Some(&entry.track.participant.identity);
        let presentation = if is_focus_main { super::tile::TilePresentation::FocusMain } else { super::tile::TilePresentation::Grid };
        jsx! {
            <div key={&entry.key} className={styles::gridItem} data-flx="voice.voice-grid-layout.grid-item">
                <VoiceParticipantTile track={entry.track.clone()} channel={channel.clone()} isPinned={is_pinned}
                    presentation={presentation} group={Some(group)} />
            </div>
        }
    }).collect();
    jsx! {
        <div ref={viewport} className={cx![styles::gridViewport, compact.then_some(styles::gridViewportCompact)]}
            data-flx="voice.voice-grid-layout.grid-viewport">
            <div className={styles::grid} data-tile-count={visible} data-total-tile-count={entries.len()}
                data-hidden-tile-count={(hidden > 0).then_some(hidden)} style={grid_style} data-flx="voice.voice-grid-layout.grid">
                {tiles}
            </div>
        </div>
    }
}
