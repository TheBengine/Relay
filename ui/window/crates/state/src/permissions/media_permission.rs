// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/permissions/system/state/MediaPermission.ts

//! Whether this page may use the microphone and the camera, as the browser says. The part for macOS that asks
//! Electron (`MacPermissions`) is left out.
use host::log::Logger;
use rx::Obs;
use wasm_bindgen::prelude::*;

static LOGGER: Logger = Logger::new("MediaPermission");

#[wasm_bindgen(inline_js = r#"
export function secure() {
	return window.isSecureContext !== false;
}
export async function watch_permissions(first, changed) {
	if (!navigator.permissions) return;
	const microphone = await navigator.permissions.query({name: 'microphone'});
	const camera = await navigator.permissions.query({name: 'camera'});
	first(microphone.state, camera.state);
	microphone.onchange = () => changed('microphone', microphone.state);
	camera.onchange = () => changed('camera', camera.state);
}
"#)]
extern "C" {
    fn secure() -> bool;
    #[wasm_bindgen(catch)]
    async fn watch_permissions(
        first: &Closure<dyn Fn(String, String)>,
        changed: &Closure<dyn Fn(String, String)>,
    ) -> Result<JsValue, JsValue>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PermissionState {
    Granted,
    Denied,
    Prompt,
}
impl PermissionState {
    fn read(state: &str) -> Self {
        match state {
            "granted" => Self::Granted,
            "denied" => Self::Denied,
            _ => Self::Prompt,
        }
    }
}

#[derive(Default)]
struct Device {
    explicitly_denied: Obs<bool>,
    state: Obs<Option<PermissionState>>,
}
impl Device {
    fn set(&self, state: PermissionState) {
        rx::batch(|| {
            self.explicitly_denied.set(state == PermissionState::Denied);
            self.state.set(Some(state));
        });
    }
}

#[derive(Default)]
pub struct MediaPermissionStore {
    microphone: Device,
    camera: Device,
    screen_recording: Device,
    initialized: Obs<bool>,
}

impl MediaPermissionStore {
    pub fn is_initialized(&self) -> bool {
        self.initialized.get()
    }

    async fn initialize(&'static self) {
        if !secure() {
            rx::batch(|| {
                for device in [&self.microphone, &self.camera, &self.screen_recording] {
                    device.set(PermissionState::Denied);
                }
                self.initialized.set(true);
            });
            return;
        }
        let first = Closure::<dyn Fn(String, String)>::new(|microphone: String, camera: String| {
            rx::batch(|| {
                self.microphone.set(PermissionState::read(&microphone));
                self.camera.set(PermissionState::read(&camera));
            });
        });
        let changed = Closure::<dyn Fn(String, String)>::new(|name: String, state: String| {
            let device = if name == "camera" { &self.camera } else { &self.microphone };
            device.set(PermissionState::read(&state));
        });
        if watch_permissions(&first, &changed).await.is_err() {
            LOGGER.debug("Failed to query permissions");
        }
        // The browser calls it as long as the page lives.
        changed.forget();
        self.initialized.set(true);
    }
}

pub fn start() {
    view::spawn(media_permission().initialize());
}

rx::store!(pub fn media_permission() -> MediaPermissionStore = MediaPermissionStore::default(););
