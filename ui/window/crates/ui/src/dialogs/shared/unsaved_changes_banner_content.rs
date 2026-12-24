// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/shared/UnsavedChangesBannerContent.tsx

use crate::state::TabData;
use crate::{Button, ButtonVariant, Trans};
use view::prelude::*;

#[derive(Clone, Copy, PartialEq)]
pub struct UnsavedChangesBannerDataFlx {
    pub text_container: &'static str,
    pub text: &'static str,
    pub actions: &'static str,
    pub reset_button: &'static str,
    pub save_button: &'static str,
}

#[component]
pub fn UnsavedChangesBannerContent(
    tab_data: TabData,
    text_class_name: Str,
    actions_class_name: Str,
    data_flx: UnsavedChangesBannerDataFlx,
    text_container_class_name: Option<Str>,
    default_save_label: Node,
) -> Node {
    let said = |text: Option<Str>, default: Node| text.map_or(default, |text| text.into_node());
    let (on_reset, on_save) = (tab_data.on_reset.clone(), tab_data.on_save.clone());
    let text = jsx! {
        <div className={text_class_name} data-flx={data_flx.text}>
            {said(tab_data.banner_text, jsx! { <Trans>"You have unsaved changes."</Trans> })}
        </div>
    };
    let save_label = if default_save_label.is_empty() { jsx! { <Trans>"Save changes"</Trans> } } else { default_save_label };
    jsx! {
        <>
            {match text_container_class_name {
                Some(class) => jsx! { <div className={class} data-flx={data_flx.text_container}>{text}</div> },
                None => text,
            }}
            <div className={actions_class_name} data-flx={data_flx.actions}>
                <Button variant={ButtonVariant::Secondary} small onClick={on_reset} data-flx={data_flx.reset_button}>
                    {said(tab_data.reset_label, jsx! { <Trans>"Reset"</Trans> })}
                </Button>
                <Button small onClick={on_save} submitting={tab_data.is_submitting}
                    variant={tab_data.save_variant.unwrap_or(ButtonVariant::Primary)} data-flx={data_flx.save_button}>
                    {said(tab_data.save_label, save_label)}
                </Button>
            </div>
        </>
    }
}
