// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/modals/{useEditGroupForm,EditGroupModal}.tsx

//! `slots::CHOOSE_IMAGE`: a picture for a group, a community or a role, chosen, checked and cut.

use base::rules::assets::Asset;
use base::tr;
use shared::expressions::file_picker::{open_file_picker, read_blob_as_data_url};
use shared::expressions::upload::{
    can_crop, format_file_size, inspect_image_file, is_asset_upload_file_allowed, is_svg_file, read_image_file_as_upload_data_url,
    recommended_hint, show_animated_avif_unsupported_modal, unsupported_file_type,
};
use shared::expressions::{open_asset_source_modal, AssetCropModal, AssetSource, AssetType};
use state::app::global_limits::get_avatar_max_size;
use state::app::i18n_display_constants::{ANIMATED_IMAGE_FORMATS, AVATAR_RECOMMENDED_SIZE_LABEL, STATIC_IMAGE_FORMATS};
use state::slots::ChooseImage;
use ui::commands::modal_commands::{self, modal};
use ui::dialogs::alerts::show_generic_error_modal;
use view::prelude::*;
use web::{Blob, File};

fn asset(policy: &str) -> Asset {
    match policy {
        "avatar" => Asset::Avatar,
        "banner" => Asset::Banner,
        "splash" => Asset::Splash,
        "embed_splash" => Asset::EmbedSplash,
        "role_icon" => Asset::RoleIcon,
        _ => Asset::GuildIcon,
    }
}

fn asset_type(crop: &str) -> AssetType {
    match crop {
        "avatar" => AssetType::Avatar,
        "guild_icon" => AssetType::GuildIcon,
        "guild_banner" => AssetType::GuildBanner,
        "profile_banner" => AssetType::ProfileBanner,
        "splash" => AssetType::Splash,
        "embed_splash" => AssetType::EmbedSplash,
        "role_icon" => AssetType::RoleIcon,
        _ => AssetType::ChannelIcon,
    }
}

async fn process(asked: &ChooseImage, file: File) -> Result<(), JsValue> {
    let max = get_avatar_max_size();
    if file.size() > max {
        show_generic_error_modal(
            Some(tr!("Icon file is too large")),
            tr!("Icon file is too large. Choose a file smaller than {imageMaxSizeLabel}.", imageMaxSizeLabel = format_file_size(max)),
        );
        return Ok(());
    }
    let is_svg = is_svg_file(&file);
    let url = read_image_file_as_upload_data_url(&file).await?;
    let can_be_cut = is_svg || can_crop(&url).await;
    if !can_be_cut && !is_asset_upload_file_allowed(asset(asked.policy), &file) {
        show_generic_error_modal(Some(tr!("Unsupported icon format")), unsupported_file_type());
        return Ok(());
    }
    let inspected = inspect_image_file(&file).await;
    if !is_svg && inspected.animated && !asked.animated {
        show_generic_error_modal(
            Some(tr!("Animated icons are not supported")),
            tr!("Animated icons are not supported. Use a static image."),
        );
        return Ok(());
    }
    if inspected.animated && inspected.format == "avif" {
        show_animated_avif_unsupported_modal();
        return Ok(());
    }
    let on_done = asked.on_done.clone();
    if !can_be_cut {
        on_done.call(url);
        return Ok(());
    }
    let on_crop = with!((on_done) move |blob: Blob| {
        let on_done = on_done.clone();
        view::spawn(async move {
            match read_blob_as_data_url(&blob).await {
                Ok(url) => on_done.call(url),
                Err(_) => show_generic_error_modal(
                    Some(tr!("Couldn't process image")),
                    tr!("Failed to process the cropped image. Try again."),
                ),
            }
        });
    });
    let asset_type = asset_type(asked.crop);
    modal_commands::push(modal(move || {
        let skip = with!((on_done, url) move || on_done.call(url.clone()));
        jsx! { <AssetCropModal assetType={asset_type} imageUrl={&url} onCropComplete={on_crop.clone()} onSkip={skip} /> }
    }));
    Ok(())
}

pub fn choose_image(asked: ChooseImage) {
    let formats = if asked.animated { ANIMATED_IMAGE_FORMATS } else { STATIC_IMAGE_FORMATS };
    let title = asked.title.clone();
    let on_pick_upload = Callback::new(move |()| {
        let asked = asked.clone();
        Box::pin(async move {
            let accept = asset(asked.policy).accept(asked.animated);
            let Some(file) = open_file_picker(&accept, false).await.into_iter().next() else { return };
            if process(&asked, file).await.is_err() {
                show_generic_error_modal(Some(tr!("Invalid image")), tr!("That image is invalid. Try another one."));
            }
        }) as _
    });
    open_asset_source_modal(AssetSource {
        title,
        upload_hint: recommended_hint(formats, get_avatar_max_size(), AVATAR_RECOMMENDED_SIZE_LABEL, None),
        on_pick_upload,
        on_select_gif: None,
    });
}
