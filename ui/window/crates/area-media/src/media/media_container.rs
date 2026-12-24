// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/embeds/media/MediaContainer.tsx. Without the press of a finger and
// without deleting a single file, which Relay does not offer.

use super::hooks::{should_show_overlays, Favorite};
use base::tr;
use css::MediaContainer as styles;
use icons::{DownloadSimpleIcon, StarIcon, Weight};
use ui::theme::rem_from_px;
use ui::utils::dimension_utils::MediaDimensions;
use ui::{FocusRing, Tooltip, TooltipPosition};
use view::prelude::*;

/// The frame around a picture with the buttons on it. `ref` and handlers go to the element.
#[component]
pub fn MediaContainer(
    class_name: Option<Str>,
    #[default(Style::new())] style: Style,
    /// Nothing without the button.
    favorite: Option<Favorite>,
    on_download_click: Option<Callback<MouseEvent>>,
    rendered: Option<MediaDimensions>,
    force_show_favorite_button: bool,
    children: Node,
    #[rest] rest: Attrs,
) -> Node {
    let fits = should_show_overlays(rendered);
    let favorite = favorite.filter(|_| force_show_favorite_button || fits);
    let download = on_download_click.filter(|_| fits);
    let has_any = favorite.is_some() || download.is_some();
    let buttons = move || jsx! {
        <div className={styles::mediaHoverAction} data-flx="channel.embeds.media.media-container.div">
            {None::<Node>}
            {download.map(|download| jsx! {
                <Tooltip text={tr!("Download")} position={TooltipPosition::Top}>
                    <FocusRing offset={-2.0}>
                        <button
                            type="button"
                            onClick={move |e: MouseEvent| {
                                e.stop_propagation();
                                download.call(e);
                            }}
                            className={styles::actionButton}
                            aria-label={tr!("Download media")}
                            data-flx="channel.embeds.media.media-container.button.download-click"
                        >
                            <DownloadSimpleIcon
                                size={rem_from_px(18.0)}
                                weight={Weight::Bold}
                                className={styles::actionIcon}
                                data-flx="channel.embeds.media.media-container.download-simple-icon"
                            />
                        </button>
                    </FocusRing>
                </Tooltip>
            })}
            {favorite.map(|Favorite { is_favorited, toggle, .. }| {
                let label = if is_favorited { tr!("Remove from favourites") } else { tr!("Add to favourites") };
                jsx! {
                    <Tooltip text={label.clone()} position={TooltipPosition::Top}>
                        <FocusRing offset={-2.0}>
                            <button
                                type="button"
                                onClick={toggle}
                                className={cx![styles::actionButton, (is_favorited, styles::favoriteButtonActive)]}
                                aria-label={label}
                                aria-pressed={is_favorited}
                                data-flx="channel.embeds.media.media-container.button.favorite-click"
                            >
                                <StarIcon
                                    size={rem_from_px(18.0)}
                                    weight={if is_favorited { Weight::Fill } else { Weight::Bold }}
                                    className={styles::actionIcon}
                                    data-flx="channel.embeds.media.media-container.star-icon"
                                />
                            </button>
                        </FocusRing>
                    </Tooltip>
                }
            })}
        </div>
    };
    jsx! {
        <div
            role="group"
            {..rest}
            className={cx![styles::mediaContainer, class_name]}
            style={style}
            onMouseDown={|| {
                if let Ok(Some(selection)) = dom::window().get_selection() {
                    let _ = selection.remove_all_ranges();
                }
            }}
            data-flx="channel.embeds.media.media-container.group.clear-text-selection"
        >
            {has_any.then(buttons)}
            {children}
        </div>
    }
}
