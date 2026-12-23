// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/pickers/shared/PickerThumbnail.tsx

use ui::hooks_shared::use_media_loading;
use ui_base::accessibility::accessibility;
use ui_base::motion::{self, AnimatePresence, Transition};
use ui_base::target;
use view::prelude::*;

/// A picture; its blurred placeholder lies over it until it is there.
#[component]
pub fn PickerThumbnail(src: Str, alt: Str, class_name: &'static str, placeholder: Option<Str>) -> Node {
    let media = use_media_loading(src.clone(), placeholder.as_ref(), true);
    let hash = media.thumb_hash_url.filter(|_| !media.loaded || media.error);
    let fade = Transition::tween(if accessibility().use_reduced_motion() { 0.0 } else { 0.2 });
    jsx! {
        <>
            {(!media.error).then(|| jsx! {
                <img src={(!src.is_empty()).then_some(src)} ref={media.media} alt={alt} className={class_name}
                    onLoad={media.on_load} onError={media.on_error} data-flx="channel.pickers.picker-thumbnail.img--2" />
            })}
            <AnimatePresence>
                {hash.map(|url| jsx! {
                    <motion::Img key="thumb-hash" src={url} alt="" aria-hidden="true" className={class_name}
                        style={style! { "position" => "absolute", "inset" => px(0) }} initial={target! { "opacity" => 1 }}
                        exit={target! { "opacity" => 0 }} transition={fade} data-flx="channel.pickers.picker-thumbnail.img" />
                })}
            </AnimatePresence>
        </>
    }
}
