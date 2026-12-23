// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/components/ClientInfo.tsx

// Without the line of the Electron app; the window says it is the web one, as it does today.

use base::tr;
use css::ClientInfo as styles;
use ui::commands::text_copy_commands;
use ui_base::focus_ring::FocusRing;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

const RELEASE_CHANNEL: &str = "stable";
const BUILD_VERSION: Option<&str> = option_env!("RELAY_WINDOW_VERSION");

#[component]
pub fn ClientInfo() -> Node {
    let info = host::client_info::client_info();
    let known = |name: Option<String>| name.unwrap_or_else(|| "Unknown".into());
    let version = BUILD_VERSION.unwrap_or("dev");
    let os_name = known(info.os_name);
    let os_version = info.os_version.filter(|version| !version.is_empty() && os_name != "macOS");
    let os = format!(
        "{os_name}{}{}",
        os_version.map(|version| format!(" {version}")).unwrap_or_default(),
        info.arch.map(|arch| format!(" ({arch})")).unwrap_or_default(),
    );
    let copy = move || {
        view::spawn(async move {
            let line = host::client_info::build_line(RELEASE_CHANNEL, version, "en-GB");
            text_copy_commands::copy(&line, false).await;
        });
    };
    jsx! {
        <Tooltip text={tr!("Click to copy")}>
            <FocusRing>
                <button type="button" onClick={copy} className={styles::button} data-flx="app.client-info.button.click">
                    <span data-flx="app.client-info.span--2">{format!("Stable Web {version}")}</span>
                    <span data-flx="app.client-info.span--4">
                        {known(info.browser_name)} " " {info.browser_version.unwrap_or_default()}
                    </span>
                    <span data-flx="app.client-info.span--5">{os}</span>
                </button>
            </FocusRing>
        </Tooltip>
    }
}
