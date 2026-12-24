// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/modals/channel_tabs/channel_permissions_tab/LayoutToggleButtons.tsx

use base::tr;
use css::ChannelPermissionsTab as styles;
use icons::{GridFourIcon, ListIcon, RowsIcon, Weight};
use state::permissions::permission_layout::permission_layout;
use ui_base::theme::rem_from_px;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

/// How lists of permissions are drawn: with descriptions or without, in one column or two.
#[component]
pub fn LayoutToggleButtons() -> Node {
    let (is_comfy, is_grid) = (permission_layout().is_comfy(), permission_layout().is_grid());
    let size = rem_from_px(20.0);
    jsx! {
        <div className={styles::layoutButtons} data-flx="channel.channel-tabs.channel-permissions-tab.layout-buttons">
            <Tooltip text={if is_comfy { tr!("Dense layout") } else { tr!("Comfy layout") }} data-flx="channel.channel-tabs.channel-permissions-tab.tooltip">
                <button type="button" className={styles::layoutButton} onClick={|| permission_layout().toggle_layout_mode()}
                    aria-label={if is_comfy { tr!("Switch to dense layout") } else { tr!("Switch to comfy layout") }}
                    data-flx="channel.channel-tabs.channel-permissions-tab.layout-button.toggle-layout-mode">
                    {if is_comfy {
                        jsx! { <RowsIcon size={size.clone()} weight={Weight::Bold} data-flx="channel.channel-tabs.channel-permissions-tab.rows-icon" /> }
                    } else {
                        jsx! { <ListIcon size={size.clone()} weight={Weight::Bold} data-flx="channel.channel-tabs.channel-permissions-tab.list-icon" /> }
                    }}
                </button>
            </Tooltip>
            <Tooltip text={if is_grid { tr!("Single column") } else { tr!("Two columns") }} data-flx="channel.channel-tabs.channel-permissions-tab.tooltip--2">
                <button type="button" className={styles::layoutButton} onClick={|| permission_layout().toggle_grid_mode()}
                    aria-label={if is_grid { tr!("Switch to single column") } else { tr!("Switch to two columns") }}
                    data-flx="channel.channel-tabs.channel-permissions-tab.layout-button.toggle-grid-mode">
                    <GridFourIcon size={size} weight={if is_grid { Weight::Fill } else { Weight::Bold }}
                        data-flx="channel.channel-tabs.channel-permissions-tab.grid-four-icon" />
                </button>
            </Tooltip>
        </div>
    }
}
