// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/components/modals/AssetCropModal.tsx and utils/AssetImageGeometry.ts

use super::image_crop_geometry::Size;
use super::image_crop_modal::ImageCropModal;
use base::rules::assets::Asset;
use base::tr;
use state::app::global_limits::get_avatar_max_size;
use view::prelude::*;
use web::Blob;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssetType {
    Avatar,
    GuildIcon,
    ChannelIcon,
    GuildBanner,
    ProfileBanner,
    Splash,
    EmbedSplash,
    RoleIcon,
}

pub struct AssetConfig {
    pub aspect_ratio: f64,
    pub round: bool,
    pub max: Size,
    pub min: Size,
    /// How much lower and higher than the usual height it may be cut.
    pub height_ratios: (f64, f64),
}

impl AssetType {
    pub fn config(self) -> AssetConfig {
        let config = |aspect_ratio, round, max: (f64, f64), min: (f64, f64), height_ratios| AssetConfig {
            aspect_ratio,
            round,
            max: Size { width: max.0, height: max.1 },
            min: Size { width: min.0, height: min.1 },
            height_ratios,
        };
        match self {
            Self::Avatar | Self::GuildIcon | Self::ChannelIcon => config(1.0, true, (1024.0, 1024.0), (256.0, 256.0), (1.0, 1.0)),
            Self::GuildBanner | Self::Splash | Self::EmbedSplash => config(16.0 / 9.0, false, (2048.0, 1152.0), (960.0, 540.0), (0.5, 1.0)),
            Self::ProfileBanner => config(17.0 / 6.0, false, (2048.0, 723.0), (680.0, 240.0), (1.0, 1.0)),
            Self::RoleIcon => config(1.0, false, (256.0, 256.0), (64.0, 64.0), (1.0, 1.0)),
        }
    }

    /// Whether the picture is fine as it is.
    pub fn can_skip_original(self, size: Size) -> bool {
        const TOLERANCE: f64 = 0.01;
        let config = self.config();
        if size.width <= 0.0 || size.height <= 0.0 || size.width > config.max.width || size.height > config.max.height {
            return false;
        }
        if self == Self::RoleIcon && (size.width < config.min.width || size.height < config.min.height) {
            return false;
        }
        let (least, most) = (config.aspect_ratio / config.height_ratios.1, config.aspect_ratio / config.height_ratios.0);
        let ratio = size.width / size.height;
        ratio >= least * (1.0 - TOLERANCE) && ratio <= most * (1.0 + TOLERANCE)
    }

    fn title(self) -> Str {
        match self {
            Self::Avatar => tr!("Crop avatar"),
            Self::GuildIcon => tr!("Crop community icon"),
            Self::ChannelIcon => tr!("Crop group icon"),
            Self::GuildBanner => tr!("Crop banner"),
            Self::ProfileBanner => tr!("Crop profile banner"),
            Self::Splash => tr!("Crop invite background"),
            Self::EmbedSplash => tr!("Crop chat embed background"),
            Self::RoleIcon => tr!("Crop role icon"),
        }
    }

    fn description(self) -> Str {
        let min = self.config().min;
        macro_rules! drag {
            ($text:literal) => {
                tr!($text, minimumWidth = min.width, minimumHeight = min.height)
            };
        }
        match self {
            Self::Avatar => drag!("Drag to reposition your avatar and use the scroll wheel or pinch to zoom. The recommended minimum size is {minimumWidth}×{minimumHeight} pixels."),
            Self::GuildIcon => drag!("Drag to reposition your community icon and use the scroll wheel or pinch to zoom. The recommended minimum size is {minimumWidth}×{minimumHeight} pixels."),
            Self::ChannelIcon => drag!("Drag to reposition your group icon and use the scroll wheel or pinch to zoom. The recommended minimum size is {minimumWidth}×{minimumHeight} pixels."),
            Self::RoleIcon => drag!("Drag to reposition your role icon and use the scroll wheel or pinch to zoom. The recommended minimum size is {minimumWidth}×{minimumHeight} pixels."),
            Self::GuildBanner => drag!("Drag to reposition your banner and use the scroll wheel or pinch to zoom. The recommended minimum size is {minimumWidth}×{minimumHeight} pixels (16:9)."),
            Self::ProfileBanner => drag!("Drag to reposition your banner and use the scroll wheel or pinch to zoom. The recommended minimum size is {minimumWidth}×{minimumHeight} pixels (17:6)."),
            Self::Splash => drag!("Drag to reposition your invite background and use the scroll wheel or pinch to zoom. The recommended minimum size is {minimumWidth}×{minimumHeight} pixels (16:9)."),
            Self::EmbedSplash => drag!("Drag to reposition your chat embed background and use the scroll wheel or pinch to zoom. The recommended minimum size is {minimumWidth}×{minimumHeight} pixels (16:9)."),
        }
    }

    fn save_label(self) -> Str {
        match self {
            Self::Avatar => tr!("Save avatar"),
            Self::GuildIcon | Self::ChannelIcon | Self::RoleIcon => tr!("Save icon"),
            Self::GuildBanner | Self::ProfileBanner => tr!("Save banner"),
            Self::Splash | Self::EmbedSplash => tr!("Save background"),
        }
    }

    fn error_message(self) -> Str {
        match self {
            Self::Avatar => tr!("Failed to crop avatar. Try again."),
            Self::GuildIcon | Self::ChannelIcon | Self::RoleIcon => tr!("Failed to crop icon. Try again."),
            Self::GuildBanner | Self::ProfileBanner => tr!("Failed to crop banner. Try again."),
            Self::Splash | Self::EmbedSplash => tr!("Failed to crop background. Try again."),
        }
    }
}

/// Cuts the picture at `image_url`. `on_skip` takes it as it is, where that is possible.
#[component]
pub fn AssetCropModal(asset_type: AssetType, image_url: Str, on_crop_complete: Callback<Blob>, on_skip: Option<Callback>) -> Node {
    let config = asset_type.config();
    let limit = if asset_type == AssetType::RoleIcon { Asset::RoleIcon.policy().max_bytes.into() } else { get_avatar_max_size() };
    jsx! {
        <ImageCropModal
            imageUrl={image_url}
            onCropComplete={on_crop_complete}
            onSkip={on_skip}
            title={asset_type.title()}
            description={asset_type.description()}
            saveButtonLabel={asset_type.save_label()}
            errorMessage={asset_type.error_message()}
            aspectRatio={config.aspect_ratio}
            round={config.round}
            max={config.max}
            sizeLimitBytes={limit}
            heightRatios={config.height_ratios}
            canSkipOriginal={move |size: Size| asset_type.can_skip_original(size)}
        />
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_that_fit_need_no_cutting() {
        let size = |width, height| Size { width, height };
        assert!(AssetType::Avatar.can_skip_original(size(512.0, 512.0)));
        assert!(!AssetType::Avatar.can_skip_original(size(2048.0, 2048.0)));
        assert!(!AssetType::Avatar.can_skip_original(size(512.0, 400.0)));
        assert!(!AssetType::RoleIcon.can_skip_original(size(32.0, 32.0)));
        assert!(AssetType::GuildBanner.can_skip_original(size(1600.0, 450.0)), "half as high is allowed");
    }
}
