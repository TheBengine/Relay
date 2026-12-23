// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::Scene;
use icons::*;
use ui::icons::directional_icons as directional;
use view::prelude::*;

pub const SCENES: &[Scene] = &[
    ("icons/own", || several(TAKING)),
    ("icons/own-size", || {
        let one = |(name, icon): &(&'static str, IconRef)| jsx! { <Icon key={*name} icon={*icon} /> };
        Node::fragment(TAKING.iter().map(one).collect())
    }),
    ("icons/directional", directional_icons),
    ("icons/badges", badges),
];

macro_rules! named {
    ($($name:ident)*) => { &[$((stringify!($name), $name::ICON)),*] };
}
type Named = &'static [(&'static str, IconRef)];
const TAKING: Named = named! {
    LockedMediaChannelIcon LockedStageChannelIcon MatureForumChannelIcon MatureMediaChannelIcon
    MatureStageChannelIcon MediaChannelIcon PrivateThreadChannelIcon StageChannelIcon ThreadChannelIcon
    AnnouncementChannelIcon EncryptedVoiceChannelIcon FluxerStaffIcon ForumChannelIcon InboxIcon
    LinkChannelIcon LockedAnnouncementChannelIcon LockedForumChannelIcon LockedLinkChannelIcon
    LockedTextChannelIcon LockedVoiceChannelIcon MatureAnnouncementChannelIcon MatureLinkChannelIcon
    MatureTextChannelIcon MatureVoiceChannelIcon SlashCommandIcon TextChannelIcon VoiceChannelIcon
};
const SMALL: Named = named! {
    BlueskyIcon DiscoverableBadgeIcon PartneredBadgeIcon UnverifiedConnectionIcon VerifiedBadgeIcon
    VerifiedConnectionIcon
};

fn several(icons: Named) -> Node {
    let all = icons.iter().map(|(name, icon)| jsx! {
        <div key={*name}>
            {*name}
            <Icon icon={*icon} size={24} />
            <Icon icon={*icon} size="1.5em" weight="bold" className="mine" style={style! { "opacity" => 0.5 }} />
            <Icon icon={*icon} size={33} weight="regular" color="crimson" data-flx="own" aria-hidden={false} id={*name} />
            <Icon icon={*icon} size={20} mirrored={false} alt="Said" />
        </div>
    });
    Node::fragment(all.collect())
}

fn directional_icons() -> Node {
    use directional::*;
    const ALL: Named = named! { ArrowBendUpLeftIcon ArrowBendUpRightIcon ArrowLeftIcon ArrowRightIcon CaretLeftIcon CaretRightIcon };
    jsx! { <>{several(ALL)}<ArrowLeftIcon mirrored />{get_collapsed_caret_angle()}</> }
}

fn badges() -> Node {
    let all = SMALL.iter().map(|(name, icon)| jsx! {
        <div key={*name}><Icon icon={*icon} />" "<Icon icon={*icon} size={40} className="mine" />" "<Icon icon={*icon} size={13} /></div>
    });
    jsx! { <>
        {all.collect::<Vec<_>>()}
        <FluxerIconMark width={40} aria-label="Fluxer" />
        <FluxerIconMark className="mine" height="3rem" data-flx="own" role="presentation" />
    </> }
}
