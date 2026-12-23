// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/permissions/system/utils/NativePermissions.ts

//! What the computer itself lets a program do. The source asks Electron; without it, as in Relay, every answer is
//! `Unsupported` and the browser's own question counts.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PermissionKind {
    Microphone,
    Camera,
    Screen,
    InputMonitoring,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativePermissionResult {
    Granted,
    Denied,
    NotDetermined,
    Unsupported,
}

pub async fn check_native_permission(_kind: PermissionKind) -> NativePermissionResult {
    NativePermissionResult::Unsupported
}

pub async fn request_native_permission(_kind: PermissionKind) -> NativePermissionResult {
    NativePermissionResult::Unsupported
}

pub async fn ensure_native_permission(_kind: PermissionKind) -> NativePermissionResult {
    NativePermissionResult::Unsupported
}

pub async fn open_native_permission_settings(_kind: PermissionKind) {}
