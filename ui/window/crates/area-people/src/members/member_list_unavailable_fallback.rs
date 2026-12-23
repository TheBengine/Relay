// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/shared/MemberListUnavailableFallback.tsx

use base::tr;
use css::MemberListUnavailableFallback as styles;
use icons::UsersIcon;
use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum MemberListUnavailable {
    #[default]
    Unavailable,
    PermissionDenied,
    Visiting,
}

#[component]
pub fn MemberListUnavailableFallback(class_name: Option<Str>, #[default(MemberListUnavailable::Unavailable)] variant: MemberListUnavailable) -> Node {
    let (title, description) = match variant {
        MemberListUnavailable::Unavailable => {
            (tr!("Member list unavailable"), Some(tr!("Member lists are temporarily unavailable in this community")))
        }
        MemberListUnavailable::PermissionDenied => {
            (tr!("You can't view members"), Some(tr!("You can't view the members of this channel in this community")))
        }
        MemberListUnavailable::Visiting => (tr!("Members are visible after you join."), None),
    };
    jsx! {
        <div className={cx![styles::container, class_name]} data-flx="channel.member-list-unavailable-fallback.div">
            <div className={styles::content} data-flx="channel.member-list-unavailable-fallback.content">
                <UsersIcon className={styles::icon} weight="fill" data-flx="channel.member-list-unavailable-fallback.icon" />
                <h3 className={styles::title} data-flx="channel.member-list-unavailable-fallback.title">{title}</h3>
                {description.map(|description| jsx! {
                    <p className={styles::description} data-flx="channel.member-list-unavailable-fallback.description">{description}</p>
                })}
            </div>
        </div>
    }
}
