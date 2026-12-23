// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useShouldAnimate.ts

use super::use_animated_media_playback::use_animated_media_playback_allowed;
use super::use_save_data::use_save_data;
use crate::user_settings;
use base::constants::user_constants::sticker_animation_options::{ALWAYS_ANIMATE, NEVER_ANIMATE};
use ui_base::accessibility::{accessibility, AnimatedMediaKind};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShouldAnimateKind {
    Avatar,
    Emoji,
    Sticker,
    Gif,
    GuildIcon,
    Banner,
    CustomStatusEmoji,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Allowance {
    Always,
    OnInteraction,
    Never,
}

fn is_kept_under_reduced_motion(kind: ShouldAnimateKind) -> bool {
    let kind = match kind {
        ShouldAnimateKind::Emoji => AnimatedMediaKind::Emoji,
        ShouldAnimateKind::Gif => AnimatedMediaKind::Gif,
        ShouldAnimateKind::Sticker => AnimatedMediaKind::Sticker,
        _ => return false,
    };
    accessibility().is_animation_kept_under_reduced_motion(kind)
}

fn kind_allowance(kind: ShouldAnimateKind) -> Allowance {
    let always = match kind {
        ShouldAnimateKind::Emoji => user_settings().get_animate_emoji(),
        ShouldAnimateKind::Gif => user_settings().get_gif_auto_play(),
        ShouldAnimateKind::Sticker => match user_settings().get_animate_stickers() {
            NEVER_ANIMATE => return Allowance::Never,
            option => option == ALWAYS_ANIMATE,
        },
        _ => false,
    };
    if always {
        Allowance::Always
    } else {
        Allowance::OnInteraction
    }
}

#[derive(Clone, Copy)]
struct Asked {
    is_animated: bool,
    allowance: Allowance,
    reduced_motion: bool,
    kept_under_reduced_motion: bool,
    is_interacting: bool,
    save_data: bool,
    window_active: bool,
}

fn decide(asked: Asked) -> bool {
    if !asked.is_animated || !asked.window_active || asked.save_data || asked.allowance == Allowance::Never {
        return false;
    }
    if asked.reduced_motion && !asked.kept_under_reduced_motion {
        return asked.is_interacting;
    }
    asked.allowance == Allowance::Always || asked.is_interacting
}

pub fn use_should_animate(kind: ShouldAnimateKind, is_animated: bool, is_hovering: bool, is_focused: bool) -> bool {
    let save_data = use_save_data();
    let window_active = use_animated_media_playback_allowed(true, is_animated);
    decide(Asked {
        is_animated,
        allowance: kind_allowance(kind),
        reduced_motion: accessibility().use_reduced_motion(),
        kept_under_reduced_motion: is_kept_under_reduced_motion(kind),
        is_interacting: is_hovering || is_focused,
        save_data,
        window_active,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decision() {
        let on = Asked {
            is_animated: true,
            allowance: Allowance::Always,
            reduced_motion: false,
            kept_under_reduced_motion: false,
            is_interacting: false,
            save_data: false,
            window_active: true,
        };
        let touched = Asked { is_interacting: true, ..on };
        assert!(decide(on));
        assert!(!decide(Asked { window_active: false, ..touched }) && !decide(Asked { save_data: true, ..touched }));
        assert!(!decide(Asked { is_animated: false, ..touched }));
        assert!(!decide(Asked { allowance: Allowance::Never, ..touched }));
        assert!(!decide(Asked { allowance: Allowance::OnInteraction, ..on }));
        assert!(decide(Asked { allowance: Allowance::OnInteraction, ..touched }));
        assert!(!decide(Asked { reduced_motion: true, ..on }) && decide(Asked { reduced_motion: true, ..touched }));
        assert!(decide(Asked { reduced_motion: true, kept_under_reduced_motion: true, ..on }));
    }
}
