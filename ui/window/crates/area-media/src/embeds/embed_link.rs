// SPDX-License-Identifier: AGPL-3.0-or-later
// From EmbedLink in fluxer_app/src/features/channel/components/embeds/channel_embed/EmbedLink.tsx

use crate::media::hooks::{open_external_url_with_warning, open_in_browser_on_middle_click};
use base::Id;
use css::ChannelEmbed as styles;
use markdown::render::{is_trusted, LinkDestinationTooltip};
use state::slots::{InAppLink, IN_APP_LINK};
use state::channels;
use ui::FocusRing;
use view::prelude::*;

/// The message and channel a preview belongs to.
pub type LinkContext = (Option<Id>, Option<Id>);

#[component]
pub fn EmbedLink(url: Str, class_name: Option<Str>, context: LinkContext, children: Node) -> Node {
    let guild = context.1.and_then(|channel| channels().get_channel(channel)).and_then(|channel| channel.guild_id);
    let open_in_app = IN_APP_LINK
        .is_filled()
        .then(|| IN_APP_LINK.call(InAppLink { url: url.clone(), guild, back: context }))
        .flatten();
    let untrusted = open_in_app.is_none() && !is_trusted(&url);
    let click = with!((url) move |e: MouseEvent| {
        e.stop_propagation();
        if let Some(open) = &open_in_app {
            e.prevent_default();
            open.run();
        } else if web_sys::Url::new(&url).is_ok() && !is_trusted(&url) {
            e.prevent_default();
            open_external_url_with_warning(&url);
        }
    });
    jsx! {
        <LinkDestinationTooltip url={url.clone()} untrusted={untrusted}>
            <FocusRing>
                <a
                    className={cx![styles::embedLink, class_name]}
                    href={url.clone()}
                    rel="noopener noreferrer"
                    target="_blank"
                    onClick={click}
                    onAuxClick={open_in_browser_on_middle_click(url, true)}
                    data-flx="channel.embeds.embed.link-component.a"
                >
                    {children}
                </a>
            </FocusRing>
        </LinkDestinationTooltip>
    }
}
