// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/permissions/system/state/MediaPermission.ts

//! Whether this page may use the microphone and the camera, as the browser says. The part for macOS that asks
//! Electron (`MacPermissions`) is left out.

use crate::slots::{MediaDevices, REFRESH_MEDIA_DEVICES};
use host::log::Logger;
use rx::{Disposer, Obs};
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
    /// Allowed now; answers whether it was not before.
    fn grant(&self) -> bool {
        let new = self.explicitly_denied.get_untracked() || self.state.get_untracked() != Some(PermissionState::Granted);
        self.set(PermissionState::Granted);
        new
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
    pub fn mark_microphone_explicitly_denied(&self) {
        self.microphone.set(PermissionState::Denied);
        LOGGER.debug("Marked microphone as explicitly denied");
    }

    pub fn mark_camera_explicitly_denied(&self) {
        self.camera.set(PermissionState::Denied);
        LOGGER.debug("Marked camera as explicitly denied");
    }

    pub fn mark_screen_recording_explicitly_denied(&self) {
        self.screen_recording.set(PermissionState::Denied);
        LOGGER.debug("Marked screen recording as explicitly denied");
    }

    /// `refresh_devices` is true in the source when not given.
    pub fn update_microphone_permission_granted(&self, refresh_devices: bool) {
        let new = self.microphone.grant();
        LOGGER.debug("Updated microphone permission to granted");
        if new && refresh_devices {
            REFRESH_MEDIA_DEVICES.call(MediaDevices::Audio);
        }
    }

    pub fn update_camera_permission_granted(&self, refresh_devices: bool) {
        let new = self.camera.grant();
        LOGGER.debug("Updated camera permission to granted");
        if new && refresh_devices {
            REFRESH_MEDIA_DEVICES.call(MediaDevices::Video);
        }
    }

    pub fn update_screen_recording_permission_granted(&self) {
        self.screen_recording.grant();
        LOGGER.debug("Updated screen recording permission to granted");
    }

    pub fn is_initialized(&self) -> bool {
        self.initialized.get()
    }

    pub fn is_microphone_explicitly_denied(&self) -> bool {
        self.microphone.explicitly_denied.get()
    }

    /// `cameraExplicitlyDenied`
    pub fn camera_explicitly_denied(&self) -> bool {
        self.camera.explicitly_denied.get()
    }

    pub fn is_screen_recording_explicitly_denied(&self) -> bool {
        self.screen_recording.explicitly_denied.get()
    }

    pub fn is_microphone_granted(&self) -> bool {
        self.microphone.state.get() == Some(PermissionState::Granted)
    }

    pub fn is_camera_granted(&self) -> bool {
        self.camera.state.get() == Some(PermissionState::Granted)
    }

    pub fn get_microphone_permission_state(&self) -> Option<PermissionState> {
        self.microphone.state.get()
    }

    pub fn get_camera_permission_state(&self) -> Option<PermissionState> {
        self.camera.state.get()
    }

    /// Calls at once and after every change, until the answer is dropped.
    pub fn add_change_listener(&'static self, callback: impl Fn() + 'static) -> Disposer {
        rx::autorun(move || {
            self.initialized.get();
            for device in [&self.microphone, &self.camera, &self.screen_recording] {
                device.state.get();
            }
            rx::untracked(&callback);
        })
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
