// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/AutocompleteGif.tsx

use super::autocomplete_types::{AutocompleteList, AutocompleteOption};
use base::{texts, tr};
use css::AutocompleteGif as styles;
use shared::use_animated_media_playback::use_animated_media_video_playback;
use shared::use_should_animate::{use_should_animate, ShouldAnimateKind};
use state::expressions::klipy_utils::parse_title_from_url;
use state::messaging::media_proxy_utils::build_static_gif_preview_url;
use ui_base::scroller::{use_scroller, Reveal, ScrollAxis, Scroller, ScrollbarTrackMode};
use view::prelude::*;

/// `/\.(mp4|webm|mov|m4v)(?:$|\?)/iu` on the path.
fn is_playable_preview(url: &str) -> bool {
    let path = url.split(['?', '#']).next().unwrap_or_default().to_lowercase();
    [".mp4", ".webm", ".mov", ".m4v"].iter().any(|ending| path.ends_with(ending))
}

#[component]
fn AutocompleteGifVideo(src: Str, may_move: bool) -> Node {
    let video = use_ref(|| None::<web::HtmlVideoElement>);
    let may_play = use_animated_media_video_playback(video, true, may_move, true);
    jsx! {
        <video ref={video} className={styles::gifVideo} muted={true} autoPlay={may_move && may_play} loop={true}
            playsInline={true} preload={if may_move { "auto" } else { "metadata" }} src={src}
            data-flx="channel.autocomplete-gif.gif-video" />
    }
}

#[component]
fn AutocompleteGifPreview(src: Str, is_active: bool) -> Node {
    let may_move = use_should_animate(ShouldAnimateKind::Gif, true, is_active, false);
    if src.is_empty() {
        return Node::Empty;
    }
    if is_playable_preview(&src) {
        return jsx! { <AutocompleteGifVideo src={src} may_move={may_move} /> };
    }
    let src = if may_move { src } else { build_static_gif_preview_url(&src, None, None) };
    jsx! { <img draggable="false" src={src} alt="" className={styles::gifVideo} data-flx="channel.autocomplete-gif.gif-image" /> }
}

#[component]
pub fn AutocompleteGif(list: AutocompleteList) -> Node {
    let scroller = use_scroller();
    let (rows, selected) = (list.rows, list.keyboard_focus_index);
    use_effect((list.options.len(), selected), move || {
        let element = rows.with(|rows| rows.get(selected).cloned().flatten())?;
        Some(Frame::next(move |_| scroller.reveal_element(&element, Reveal::default())))
    });
    let gifs = list.options.iter().enumerate().filter_map(|(index, option)| {
        let AutocompleteOption::Gif(gif) = option else { return None };
        let title = if gif.title.is_empty() { parse_title_from_url(&gif.url) } else { gif.title.clone() };
        let is_active = list.is_active(index);
        let (on_select, enter, leave) = (list.on_select.clone(), list.on_mouse_enter.clone(), list.on_mouse_leave.clone());
        Some(jsx! {
            <button type="button" key={gif.id.clone()} id={list.option_id(index)} ref={list.row(index)}
                className={cx![styles::gifButton, is_active.then_some(styles::gifButtonSelected)]}
                onClick={move || on_select.call(index)} onMouseEnter={move || enter.call(index)} onMouseLeave={move || leave.run()}
                aria-label={title} role="option" aria-selected={if index == selected { "true" } else { "false" }} tabIndex={-1}
                data-flx="channel.autocomplete-gif.gif-button.select">
                <div className={styles::gifVideoWrapper} data-flx="channel.autocomplete-gif.gif-video-wrapper">
                    <AutocompleteGifPreview src={gif.proxy_src.clone()} is_active={is_active} />
                </div>
            </button>
        })
    });
    let gifs: Vec<Node> = gifs.collect();
    if gifs.is_empty() {
        return jsx! { <div className={styles::empty} data-flx="channel.autocomplete-gif.empty">{tr!("No GIFs match")}</div> };
    }
    jsx! {
        <div className={styles::container} data-flx="channel.autocomplete-gif.container">
            <div className={styles::heading} data-flx="channel.autocomplete-gif.heading">
                <span data-flx="channel.autocomplete-gif.span">{tr!(texts::GIFS)}</span>
            </div>
            <Scroller handle={scroller} className={styles::scroller} orientation={ScrollAxis::Horizontal} fade={true}
                scrollbar_track_mode={ScrollbarTrackMode::Reserve} key="autocomplete-gif-scroller"
                data-flx="channel.autocomplete-gif.scroller">
                {gifs}
            </Scroller>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::is_playable_preview;

    #[test]
    fn films_by_their_path() {
        assert!(is_playable_preview("https://a.b/c.MP4?x=1"));
        assert!(!is_playable_preview("https://a.b/c.gif?x=a.mp4"));
    }
}
