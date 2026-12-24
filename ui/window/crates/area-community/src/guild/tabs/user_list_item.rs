// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/modals/guild_tabs/UserListItem.tsx

use base::texts;
use css::MemberListStyles as styles;
use icons::{DotsThreeVerticalIcon, Weight};
use ui_base::tooltip::Tooltip;
use view::prelude::*;

/// `on_context_menu` hears whether the button with the three dots was pressed.
#[component]
pub fn UserListItem(avatar_url: Str, display_name: Str, tag: Str, is_menu_active: bool, on_context_menu: Callback<(MouseEvent, bool)>) -> Node {
    let by_button = with!((on_context_menu) move |event: MouseEvent| {
        event.stop_propagation();
        on_context_menu.call((event, true));
    });
    jsx! {
        <div className={styles::memberItemWrapper} data-flx="guild.guild-tabs.user-list-item.member-item-wrapper">
            <div role="group" className={styles::memberItem} data-non-interactive="true"
                onContextMenu={move |event: MouseEvent| on_context_menu.call((event, false))}
                data-flx="guild.guild-tabs.user-list-item.member-item.context-menu">
                <div className={styles::memberMain} data-flx="guild.guild-tabs.user-list-item.member-main">
                    <div className={styles::avatarWrapper} data-flx="guild.guild-tabs.user-list-item.avatar-wrapper">
                        <img src={avatar_url} alt="" className={styles::avatar} data-flx="guild.guild-tabs.user-list-item.avatar" />
                    </div>
                    <div className={styles::memberInfo} data-flx="guild.guild-tabs.user-list-item.member-info">
                        <div className={styles::nameRow} data-flx="guild.guild-tabs.user-list-item.name-row">
                            <span className={styles::displayName} data-flx="guild.guild-tabs.user-list-item.display-name">{display_name}</span>
                        </div>
                        {(!tag.is_empty()).then(|| jsx! {
                            <span className={styles::tag} data-flx="guild.guild-tabs.user-list-item.tag">{tag}</span>
                        })}
                    </div>
                </div>
                <div className={styles::memberActions} data-flx="guild.guild-tabs.user-list-item.member-actions">
                    <Tooltip text={texts::MORE_OPTIONS}>
                        <button type="button" className={cx![styles::moreButton, (is_menu_active, styles::moreButtonActive)]} onClick={by_button}
                            data-flx="guild.guild-tabs.user-list-item.more-button.stop-propagation">
                            <DotsThreeVerticalIcon weight={Weight::Bold} className={styles::moreButtonIcon}
                                data-flx="guild.guild-tabs.user-list-item.more-button-icon" />
                        </button>
                    </Tooltip>
                </div>
            </div>
        </div>
    }
}
