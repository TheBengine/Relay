// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/my_profile_tab/{AvatarUploader,BannerUploader}.tsx

//! "Change avatar" and "Change banner". The choices for one community and the offers to buy are left out.

use crate::user::tabs::said;
use base::rules::assets::Asset;
use base::tr;
use css::{AvatarUploader as avatar_styles, BannerUploader as banner_styles};
use shared::expressions::file_picker::{open_file_picker, read_blob_as_data_url};
use shared::expressions::upload::{
    can_crop, format_file_size, inspect_image_file, is_asset_upload_file_allowed, is_svg_file, minimum_hint,
    read_image_file_as_upload_data_url, recommended_hint, show_animated_avif_unsupported_modal, unsupported_file_type,
};
use shared::expressions::{open_asset_source_modal, AssetCropModal, AssetSource, AssetType};
use state::app::global_limits::get_avatar_max_size;
use state::app::i18n_display_constants::{
    ANIMATED_AVATAR_FORMATS, ANIMATED_IMAGE_FORMATS, AVATAR_RECOMMENDED_SIZE_LABEL, BANNER_ASPECT_RATIO_LABEL, BANNER_MINIMUM_SIZE_LABEL,
    STATIC_IMAGE_FORMATS,
};
use state::app::limit_resolver_adapter::resolve;
use ui::commands::modal_commands::{self, modal};
use ui::dialogs::alerts::show_generic_error_modal;
use ui::{Button, ButtonVariant};
use view::prelude::*;
use web::{Blob, File};

fn could_not_upload(kind: Asset, message: Str) {
    let title = if kind == Asset::Avatar { tr!("Couldn't upload avatar") } else { tr!("Couldn't upload banner") };
    show_generic_error_modal(Some(title), message);
}

fn is_enabled(limit: &'static str) -> bool {
    resolve(limit, 0.0) > 0.0
}

/// Checks the file and lets the person cut it.
async fn process(kind: Asset, file: File, on_change: Callback<Str>) -> Result<(), JsValue> {
    let is_avatar = kind == Asset::Avatar;
    let max = get_avatar_max_size();
    if file.size() > max {
        let label = format_file_size(max);
        could_not_upload(kind, if is_avatar {
            tr!("Avatar file is too large. Choose a file smaller than {imageMaxSizeLabel}.", imageMaxSizeLabel = label)
        } else {
            tr!("Banner file is too large. Choose a file smaller than {imageMaxSizeLabel}.", imageMaxSizeLabel = label)
        });
        return Ok(());
    }
    let is_svg = is_svg_file(&file);
    let url = read_image_file_as_upload_data_url(&file).await?;
    let can_be_cut = is_svg || can_crop(&url).await;
    if is_avatar && !can_be_cut && !is_asset_upload_file_allowed(kind, &file) {
        could_not_upload(kind, unsupported_file_type());
        return Ok(());
    }
    let inspected = inspect_image_file(&file).await;
    if is_avatar && inspected.animated && !is_enabled("feature_animated_avatar") {
        show_generic_error_modal(
            Some(tr!("Animated avatars not available")),
            tr!("Animated avatars ({ANIMATED_AVATAR_FORMATS}) are not available on this instance. Upload a static image instead.", ANIMATED_AVATAR_FORMATS),
        );
        return Ok(());
    }
    if inspected.animated && inspected.format == "avif" {
        show_animated_avif_unsupported_modal();
        return Ok(());
    }
    if is_avatar && !can_be_cut {
        on_change.call(url);
        return Ok(());
    }
    let on_crop = with!((on_change) move |blob: Blob| {
        let on_change = on_change.clone();
        view::spawn(async move {
            match read_blob_as_data_url(&blob).await {
                Ok(url) => on_change.call(url),
                Err(_) => could_not_upload(kind, tr!("Failed to process the cropped image. Try again.")),
            }
        });
    });
    let asset_type = if is_avatar { AssetType::Avatar } else { AssetType::ProfileBanner };
    modal_commands::push(modal(move || {
        let skip = with!((on_change, url) move || on_change.call(url.clone()));
        jsx! { <AssetCropModal assetType={asset_type} imageUrl={&url} onCropComplete={on_crop.clone()} onSkip={skip} /> }
    }));
    Ok(())
}

async fn process_or_say(kind: Asset, file: File, on_change: Callback<Str>) {
    if process(kind, file, on_change).await.is_err() {
        could_not_upload(kind, tr!("That image is invalid. Try another one."));
    }
}

fn open_source(kind: Asset, on_change: Callback<Str>) {
    let max = get_avatar_max_size();
    let (title, upload_hint) = if kind == Asset::Avatar {
        let formats = if is_enabled("feature_animated_avatar") { ANIMATED_IMAGE_FORMATS } else { STATIC_IMAGE_FORMATS };
        (tr!("Change avatar"), recommended_hint(formats, max, AVATAR_RECOMMENDED_SIZE_LABEL, None))
    } else {
        (tr!("Change banner"), minimum_hint(ANIMATED_IMAGE_FORMATS, max, BANNER_MINIMUM_SIZE_LABEL, BANNER_ASPECT_RATIO_LABEL))
    };
    let on_select_gif = with!((on_change) move |file: File| view::spawn(process_or_say(kind, file, on_change.clone())));
    open_asset_source_modal(AssetSource {
        title,
        upload_hint,
        on_pick_upload: Callback::new(move |()| {
            let on_change = on_change.clone();
            Box::pin(async move {
                if let Some(file) = open_file_picker(&kind.accept(true), false).await.into_iter().next() {
                    process_or_say(kind, file, on_change).await;
                }
            }) as _
        }),
        on_select_gif: Some(Callback::new(on_select_gif)),
    });
}

#[component]
pub fn AvatarUploader(has_avatar: bool, on_change: Callback<Str>, on_clear: Callback, disabled: bool, error_message: Option<Str>) -> Node {
    use avatar_styles as styles;
    jsx! {
        <div data-flx="user.my-profile-tab.avatar-uploader.div--2">
            <div className={styles::label} data-flx="user.my-profile-tab.avatar-uploader.label--2">{said("Avatar")}</div>
            <div className={styles::buttonGroup} data-flx="user.my-profile-tab.avatar-uploader.button-group--2">
                <Button small onClick={move || open_source(Asset::Avatar, on_change.clone())} disabled={disabled}
                    data-flx="user.my-profile-tab.avatar-uploader.button.avatar-upload--2">
                    {said("Change avatar")}
                </Button>
                {has_avatar.then(|| jsx! {
                    <Button variant={ButtonVariant::Secondary} small onClick={move || on_clear.run()} disabled={disabled}
                        data-flx="user.my-profile-tab.avatar-uploader.button.avatar-clear">
                        {said("Remove avatar")}
                    </Button>
                })}
            </div>
            {error_message.map(|message| jsx! {
                <p className={styles::errorMessage} data-flx="user.my-profile-tab.avatar-uploader.error-message--2">{message}</p>
            })}
        </div>
    }
}

#[component]
pub fn BannerUploader(has_banner: bool, on_change: Callback<Str>, on_clear: Callback, disabled: bool, error_message: Option<Str>) -> Node {
    use banner_styles as styles;
    let can_upload = is_enabled("feature_animated_banner");
    jsx! {
        <div data-flx="user.my-profile-tab.banner-uploader.div--2">
            <div className={styles::label} data-flx="user.my-profile-tab.banner-uploader.label--2">{said("Banner")}</div>
            {(can_upload || has_banner).then(|| jsx! {
                <div className={styles::buttonGroup} data-flx="user.my-profile-tab.banner-uploader.button-group--2">
                    {can_upload.then(|| jsx! {
                        <Button small onClick={move || open_source(Asset::Banner, on_change.clone())} disabled={disabled}
                            data-flx="user.my-profile-tab.banner-uploader.button.banner-upload--2">
                            {said("Change banner")}
                        </Button>
                    })}
                    {has_banner.then(|| jsx! {
                        <Button variant={ButtonVariant::Secondary} small onClick={move || on_clear.run()} disabled={disabled}
                            data-flx="user.my-profile-tab.banner-uploader.button.banner-clear">
                            {said("Remove banner")}
                        </Button>
                    })}
                </div>
            })}
            {(!can_upload).then(|| jsx! {
                <div className={styles::description} data-flx="user.my-profile-tab.banner-uploader.description--3">
                    {tr!("Profile banners are not enabled on this instance.")}
                </div>
            })}
            {error_message.map(|message| jsx! {
                <p className={styles::errorMessage} data-flx="user.my-profile-tab.banner-uploader.error-message--2">{message}</p>
            })}
        </div>
    }
}
