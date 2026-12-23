// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/SoftwareEncoderNagbar.tsx

use super::nagbar::Nagbar;
use super::nagbar_button::NagbarButton;
use super::nagbar_content::NagbarContent;
use super::nagbar_tones;
use crate::awaiting::user_area::{
    dismiss_software_encoder_warning, dismiss_software_encoder_warning_forever, software_encoder_warning, SoftwareCodec,
};
use base::{texts, tr};
use view::prelude::*;

fn warning(shown: SoftwareCodec) -> Str {
    let codec = shown.codec.map_or_else(|| tr!(texts::UNKNOWN), |codec| codec.to_uppercase().into());
    if shown.decodes {
        tr!("Screen share is using software decoding ({codec}). Playback may stutter and CPU usage may increase. Your GPU may not support hardware decoding for this codec.", codec = codec)
    } else {
        tr!("Screen share is using software encoding ({codec}). Quality may be reduced and CPU usage increased. Your GPU may not support hardware encoding for this codec.", codec = codec)
    }
}

#[component]
pub fn SoftwareEncoderNagbar() -> Node {
    let Some(shown) = software_encoder_warning() else { return Node::Empty };
    let tone = nagbar_tones::ENCODER;
    jsx! {
        <Nagbar backgroundColor={tone.background_color} textColor={tone.text_color} dismissible={true}
            onDismiss={dismiss_software_encoder_warning}>
            <NagbarContent message={warning(shown)}
                actions={jsx! {
                    <>
                        <NagbarButton onClick={dismiss_software_encoder_warning}>{tr!(texts::DISMISS)}</NagbarButton>
                        <NagbarButton onClick={dismiss_software_encoder_warning_forever}>{tr!("Don't show again")}</NagbarButton>
                    </>
                }} />
        </Nagbar>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_codec() {
        assert!(warning(SoftwareCodec { codec: Some("h264".into()), decodes: false }).contains("software encoding (H264)."));
        assert!(warning(SoftwareCodec { codec: None, decodes: true }).contains("software decoding (Unknown)."));
    }
}
