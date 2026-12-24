// SPDX-License-Identifier: AGPL-3.0-or-later
// Of fluxer_app/src/features/channel/components/channel_view/{VoiceChannelView,DMChannelView}.tsx

use ui::state::context_menu::context_menu;
use view::prelude::*;

/// The header stays over a call while something of it is open.
pub fn use_chrome_pin() -> (Ref<Option<HtmlElement>>, bool, Callback<bool>, Callback<bool>) {
    let chrome = use_ref(|| None::<HtmlElement>);
    let by_header = use_state(|| false);
    let by_stream_info = use_state(|| false);
    let target = context_menu().current().and_then(|menu| menu.target);
    let by_menu = chrome.get().zip(target).is_some_and(|(chrome, target)| chrome.contains(Some(&target)));
    let set_by_header = use_callback((), move |pinned: bool| by_header.set(pinned));
    let set_by_stream_info = use_callback((), move |pinned: bool| by_stream_info.set(pinned));
    (chrome, by_header.get() || by_stream_info.get() || by_menu, set_by_header, set_by_stream_info)
}
