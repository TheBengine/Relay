// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/modals/channel_tabs/channel_overview_tab/SlowmodeControl.tsx

use super::settings_control_row::SettingsControlRow;
use super::shared::FormInputs;
use base::constants::limit_constants::{CHANNEL_RATE_LIMIT_PER_USER_MAX, CHANNEL_RATE_LIMIT_PER_USER_MIN};
use base::{time, tr, Permissions};
use css::ChannelOverviewTab as styles;
use state::permissions::permission_utils::format_permission_label;
use state::user::locale_utils::get_formatting_locale;
use ui::components::form::{Field, FormHandle, Rules};
use ui::components::slider::Slider;
use view::prelude::*;

const STOP_SECONDS: [f64; 14] = [0.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0, 900.0, 1800.0, 3600.0, 7200.0, 21600.0];
const MARKER_SECONDS: [f64; 4] = [0.0, 60.0, 3600.0, 21600.0];

fn duration_parts(seconds: u32) -> Vec<(u32, &'static str)> {
    let parts = [(seconds / 3600, "hour"), (seconds % 3600 / 60, "minute"), (seconds % 60, "second")];
    parts.into_iter().filter(|(value, _)| *value > 0).collect()
}

fn format_slowmode_duration(seconds: u32) -> Str {
    if seconds == 0 {
        return tr!("Off");
    }
    let locale = get_formatting_locale();
    let part = |(value, unit): (u32, &str)| {
        time::local_number(value.into(), &locale, &format!(r#"{{"style":"unit","unit":"{unit}","unitDisplay":"long"}}"#))
    };
    let parts = duration_parts(seconds).into_iter().map(part).collect();
    time::list(parts, &locale, r#"{"style":"long","type":"unit"}"#).into()
}

/// `field`: `slowmode`, or the one new threads begin with.
#[component]
pub fn SlowmodeControl(form: FormHandle<FormInputs>, field: Field<FormInputs, u32>, label: Option<Str>) -> Node {
    let control = form.control(field, Rules::new());
    let label = label.unwrap_or_else(|| tr!("Slowmode"));
    let bypass = format_permission_label(Permissions::BYPASS_SLOWMODE, false);
    let seconds = f64::from(control.value);
    jsx! {
        <SettingsControlRow label={label.clone()} dataFlx="channel.channel-tabs.channel-overview-tab.slowmode-control"
            description={tr!("Wait between messages. Members with \"{bypass}\" can bypass this.", bypass = bypass)}>
            <div className={styles::settingsSliderControl} data-flx="channel.channel-tabs.channel-overview-tab.slowmode-control.settings-slider-control">
                <Slider value={seconds} defaultValue={seconds} factoryDefaultValue={0.0} step={1.0} equidistant
                    minValue={f64::from(CHANNEL_RATE_LIMIT_PER_USER_MIN)} maxValue={f64::from(CHANNEL_RATE_LIMIT_PER_USER_MAX)}
                    markers={STOP_SECONDS.to_vec()} ariaLabel={label} ariaValueText={format_slowmode_duration(control.value)}
                    onMarkerRender={|seconds: f64| match MARKER_SECONDS.contains(&seconds) {
                        true => format_slowmode_duration(seconds as u32).into_node(),
                        false => Node::Empty,
                    }}
                    onValueRender={|seconds: f64| format_slowmode_duration(seconds.round() as u32).into_node()}
                    onValueChange={move |seconds: f64| control.on_change.call(seconds.round() as u32)}
                    data-flx="channel.channel-tabs.channel-overview-tab.slowmode-control.slider" />
            </div>
        </SettingsControlRow>
    }
}

#[cfg(test)]
mod tests {
    use super::duration_parts;

    #[test]
    fn a_duration_is_told_in_its_whole_parts() {
        assert_eq!(duration_parts(5), [(5, "second")]);
        assert_eq!(duration_parts(900), [(15, "minute")]);
        assert_eq!(duration_parts(5430), [(1, "hour"), (30, "minute"), (30, "second")]);
    }
}
