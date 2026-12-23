// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/{ChannelItemContent,ChannelItemIcon}.tsx

use css::{ChannelItem as styles, ChannelItemIcon as icon_styles};
use icons::{Icon, IconRef};
use state::input::keyboard_utils::stop_propagation_on_enter_space;
use ui_base::focus_ring::{FocusRing, Offset};
use ui_base::hooks::{use_text_overflow, TextOverflow};
use ui_base::tooltip::Tooltip;
use view::prelude::*;

/// Sign, name and buttons of a row.
#[component]
pub fn ChannelItemContent(icon: Node, name: Str, actions: Node, is_category: bool, name_class_name: Option<Str>) -> Node {
    let name_ref = use_ref(|| None::<HtmlElement>);
    let is_name_overflowing = use_text_overflow(name_ref, Some(&*name), TextOverflow::default());
    let name_tooltip = if is_name_overflowing { name.clone() } else { Str::default() };
    if is_category {
        return jsx! {
            <>
                <div className={styles::categoryContent} aria-hidden="true" data-flx="app.channel-item-content.category-content">
                    <Tooltip text={name_tooltip}>
                        <span ref={name_ref} className={cx![styles::categoryName, name_class_name]}
                            data-flx="app.channel-item-content.category-name">{name}</span>
                    </Tooltip>
                </div>
                {(!actions.is_empty()).then(|| jsx! {
                    <div className={styles::channelItemActions} data-flx="app.channel-item-content.channel-item-actions">{actions}</div>
                })}
            </>
        };
    }
    jsx! {
        <>
            {(!icon.is_empty()).then(|| jsx! {
                <Tooltip text={name.clone()}><div aria-hidden="true" data-flx="app.channel-item-content.div">{icon}</div></Tooltip>
            })}
            <Tooltip text={name_tooltip}>
                <span ref={name_ref} className={cx![styles::channelName, name_class_name]} aria-hidden="true"
                    data-flx="app.channel-item-content.channel-name">{name}</span>
            </Tooltip>
            {(!actions.is_empty()).then(|| jsx! {
                <div className={styles::channelItemActions} data-flx="app.channel-item-content.channel-item-actions--2">{actions}</div>
            })}
        </>
    }
}

/// A button at the end of a row.
#[component]
pub fn ChannelItemIcon(
    icon: IconRef,
    label: Str,
    on_click: Option<Callback>,
    class_name: Option<Str>,
    selected: bool,
    #[default(-1)] tab_index: i32,
) -> Node {
    jsx! {
        <Tooltip text={label.clone()}>
            <FocusRing offset={Offset::all(-2.0)} ringClassName={icon_styles::iconFocusRing}>
                <button type="button" tabIndex={tab_index}
                    className={cx![
                        icon_styles::iconButton,
                        if selected { icon_styles::iconButtonSelected } else { icon_styles::iconButtonDefault },
                        class_name,
                    ]}
                    aria-label={label}
                    onClick={move |e: MouseEvent| {
                        e.stop_propagation();
                        if let Some(on_click) = &on_click {
                            on_click.run();
                        }
                    }}
                    onKeyDown={|e: KeyboardEvent| stop_propagation_on_enter_space(&e)}
                    data-flx="app.channel-item-icon.icon-button.stop-propagation">
                    <Icon icon={icon} className={icon_styles::icon} data-flx="app.channel-item-icon.icon" />
                </button>
            </FocusRing>
        </Tooltip>
    }
}
