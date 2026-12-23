# Fluxer client: host detection, `window.electron`, and the REST contract

Source: Fluxer at commit `506ff4b`, read from `/tmp/fluxer-build/src`. All paths below are relative to that folder. Line numbers are for that commit. Nothing was built or run; every statement comes from reading the code. Where a statement depends on `wry` or WebView2 behaviour rather than on Fluxer code, it says so.

## Summary for stage 1

1. The client has two independent switches, and the plan treats them as one.
   - "Electron mode" is `window.electron !== undefined` (`fluxer_app/src/features/ui/utils/ElectronRuntime.ts:5-14`).
   - "Desktop local app mode" is the document origin being exactly `fluxer-app://app` (`fluxer_app/src/features/platform/DesktopLocalAppRuntime.ts:9-21`, `packages/desktop_ipc/src/LocalAppRouteContract.ts:3-6`).
   The native gateway transport, the per-instance local API proxy and the desktop runtime transactions all need the second switch, not the first.
2. On Windows, `wry` serves a custom scheme as `http://<scheme>.<host>/` (or `https://` with `with_https_scheme(true)`). This comes from the `wry` documentation and was not checked in this tree. So a Relay page at "`relay-app://app/`" really has the origin `https://relay-app.app`. Desktop local app mode can therefore never be on in Relay's window without patching Fluxer.
3. Because of point 2, `nativeGatewayTransport` in the shim is ignored (`fluxer_app/src/features/gateway/transport/GatewayWireTransport.ts:763-776`). The client opens `new WebSocket(url)` (`GatewayWireTransport.ts:189`). WebView2 custom scheme handlers cannot answer a WebSocket upgrade (WebView2 behaviour, not checked here). The simplest fix that needs no Fluxer patch: the init script replaces `window.WebSocket` with a small class that forwards frames over wry IPC.
4. Defining `window.electron` at all makes things worse in stage 1:
   - The sign-in screen then needs `desktopRuntimeConfig.initialInput()`, or it shows "Could not load this page" (`fluxer_app/src/features/auth/flow/AuthRuntimeTargetBoundary.tsx:175-187, 260-335`).
   - It also uses an instance picker policy instead of a fixed instance (`AuthRuntimeTargetBoundary.tsx:222-239` with `fluxer_app/src/features/auth/state/AuthRuntimeTarget.tsx:46-70`, `fluxer_app/src/features/auth/flow/AuthLoginLayout.tsx:458`).
   Recommendation: stage 1 runs as a plain browser document, with no `window.electron`.
5. The REST client only sends `Authorization` to an API base on the same origin as the page (`fluxer_app/src/features/platform/transport/RestTransport.ts:460-473, 602-614`). A separate `relay-app://api/` origin, as in plan Task 2, would get no token. Discovery must also declare an `api` on the same origin it was served from (`packages/instance_bootstrap/src/Discovery.ts:434-445`). Serve the API under the page origin, for example `https://relay-app.app/api/v1/...`.
6. Discovery endpoints must be absolute `http(s)` URLs, and the gateway must be `ws(s)` (`packages/instance_bootstrap/src/Discovery.ts:536-565`, `packages/instance_bootstrap/src/NetworkOrigin.ts:56-64, 134-177`). `relay-app://api` is rejected.
7. The client routes by path: `/` redirects to `/channels/@me` (`fluxer_app/inline_scripts/root-redirect.js:3-8`), and there are routes such as `/login` (`fluxer_app/src/app/Routes.ts:20`). The scheme handler must answer unknown non-asset paths with `index.html`, not 404. This changes the plan's Task 2 test.

## 1. Desktop host detection

### 1.1 What "desktop" means in the code

| Check | Definition | File |
|---|---|---|
| `isElectron()` | `window.electron !== undefined` | `fluxer_app/src/features/ui/utils/ElectronRuntime.ts:5-14` |
| `hasUnavailableElectronNativeContext()` | `window.electron == null` and the user agent matches `/\bElectron\/\d+(?:\.\d+)*/` | `ElectronRuntime.ts:16-25` |
| `getElectronAPI()` | `null` unless `isElectron()`, else `window.electron ?? null` | `fluxer_app/src/features/ui/utils/NativeUtils.ts:15-24` |
| `isDesktop()` | same as `isElectron()` | `NativeUtils.ts:26-28` |
| `isDesktopLocalAppOrigin(protocol, hostname)` | `protocol === 'fluxer-app:' && hostname === 'app'` | `fluxer_app/src/features/platform/DesktopLocalAppRuntime.ts:9-11` |
| `isDesktopLocalAppDocument()` | `isDesktopLocalAppOrigin(window.location.protocol, window.location.hostname)`, cached | `DesktopLocalAppRuntime.ts:13-21` |

Constants: `DESKTOP_LOCAL_APP_SCHEME = 'fluxer-app'`, `DESKTOP_LOCAL_APP_HOST = 'app'`, `DESKTOP_LOCAL_APP_ORIGIN = 'fluxer-app://app'`, `LOCAL_APP_API_PATH_PREFIX = '/api'` (`packages/desktop_ipc/src/LocalAppRouteContract.ts:3-9`). In local app mode, REST goes to `fluxer-app://app/api/<encodeURIComponent(instanceKey)>` (`DesktopLocalAppRuntime.ts:38-41`). The Electron main process then proxies it.

User agent: the only user agent check is the `Electron/` test above. Do not add `Electron/` to WebView2's user agent. Without `window.electron`, it would make `navigateToExternalURL` throw (`NativeUtils.ts:181-195`) and would turn the service worker off (`fluxer_app/src/features/platform/service_worker/Register.ts:14`). No other flag or user agent token is read.

What `isDesktopLocalAppDocument()` switches (all need the exact `fluxer-app://app` origin):
- REST transport base: `runtimeTransportApiEndpoint` (`fluxer_app/src/features/app/state/DesktopRuntimeTransaction.ts:51-64`). Cross-instance paths: `fluxer_app/src/features/platform/transport/InstanceHTTP.ts:84-93`.
- Runtime changes must go through `desktopRuntimeConfig.prepare/commit/...` (`DesktopRuntimeTransaction.ts:62-64`, `fluxer_app/src/features/app/state/RuntimeConfig.ts:386-394, 418-420`).
- Native gateway transport (`GatewayWireTransport.ts:763-776`).
- Signed-out instance activation from the page origin is skipped (`fluxer_app/src/app/AppBootstrap.tsx:168-171`).
- Inline scripts skip work: `preboot-gateway.js:6`, `boot-state.js:4`.

### 1.2 The `FLUXER_DESKTOP_RENDERER` build flag

It is read only in `fluxer_app/rspack.config.mjs:520`. Nothing under `fluxer_app/src` or `packages` reads it at runtime. It only changes the build output:
- No `PUBLIC_ASSET_BASE_URL` and no static CDN endpoint (`rspack.config.mjs:624-627`).
- Only the `main` entry, no service worker `sw` entry (`rspack.config.mjs:650-655`).
- `crossOriginLoading` off (`rspack.config.mjs:661`).
- Asset files for desktop modules (CJK fonts, grammars, DeepFilterNet, camera effects) go into `assets/<moduleName>/...` (`rspack.config.mjs:62-105, 901`).
- No `entryRecoveryMarkerPlugin`, no `authEntryDocumentPlugin` (`auth-index.html`), no subresource integrity (`rspack.config.mjs:931-936`).
- `index.html` gets `publicPath: '/'` and `<meta name="fluxer-boot-state-format">` instead of the app shell build meta (`rspack.config.mjs:944-946`, `packages/desktop_ipc/src/BootStateContract.ts:5`).
- `fluxer_static/web` is copied to `dist/web` (`rspack.config.mjs:955-962`).
- A module map records `desktopRenderer` (`rspack.config.mjs:1003`).

The flag does not make the client think it is on desktop. A desktop renderer build loaded from `https://relay-app.app` with no `window.electron` behaves like the web client. Without `desktopModules`, the desktop module requests resolve to `null` (`fluxer_app/src/features/platform/utils/DesktopModuleRequest.ts:21-23` and the `load` function after it). The assets are still in `dist`, so serving them should work, but this is unverified (see section 8).

### 1.3 Expected origin

| Mode | Origin | How Relay could get it |
|---|---|---|
| Desktop local app | `fluxer-app://app` exactly | Not possible with wry on Windows (see summary point 2), unless the constants in `LocalAppRouteContract.ts:3-6` are patched to `https:` and `relay-app.app`. That patch would switch on runtime transactions, the per-instance `/api/<key>` routing and the need for `desktopRuntimeConfig`. Not recommended for stage 1. |
| Browser | any `http:` or `https:` origin | `https://relay-app.app` through `with_https_scheme(true)`. Use `https` so the page is a secure context (`crypto.randomUUID`, `crypto.subtle`, see `fluxer_app/src/features/platform/utils/RandomUuid.ts` and `fluxer_app/src/features/platform/utils/SecureContext.ts`). |

The browser sign-in path rejects any document protocol other than `http:` or `https:` with "unsupported document protocol" (`AuthRuntimeTargetBoundary.tsx:152-161`). So a Linux WebKitGTK window at `relay-app://app` would fail too. This is consistent with plan Task 7 using headless Chromium on a loopback `http` origin.

## 2. The `window.electron` surface

### 2.1 Where the type lives

`ElectronAPI` is not in `packages/desktop_ipc/src/DesktopBridgeTypes.ts`. That file only has helper types. The interface is in `fluxer_app/src/types/electron.d.ts:257-440`. The Electron shell's copy is in `fluxer_desktop/src/common/Types.ts:271`.

### 2.2 All members (`electron.d.ts:257-440`)

Required (no `?`): `platform`, `buildChannel`, `openExternal`, `downloadFile`, `onUpdaterEvent`, `updaterCheck`, `getDesktopSources`, `selectDisplayMediaSource`, `getDesktopInfo`, `getInitialDeepLink`, `onDeepLink`, `onTextareaContextMenu`, `onNotificationClick`, `showNotification`, `closeNotification`, `closeNotifications`, `onSpellcheckStateChanged`, `spellcheckGetAvailableLanguages`, `spellcheckSetState`, `autostartEnable`, `autostartDisable`, `autostartIsEnabled`, `autostartIsInitialized`, `autostartMarkInitialized`, `globalKeyHookStart`, `globalKeyHookStop`, `onGlobalKeyEvent`, `onGlobalMouseEvent`, `checkInputMonitoringAccess`, `checkMediaAccess`, `requestMediaAccess`, `openInputMonitoringSettings`, `openMediaAccessSettings`, `setZoomFactor`.

Optional: `localDevelopmentInstanceUrl`, `offlineBuild`, `updaterDownload`, `updaterInstall`, `getSystemIdleTimeMs`, `onDisplayMediaPortalEmpty`, `setDisplayMediaPortalPreference`, `getGpuInfo`, `getAppMetrics`, `getDesktopWindowBehaviorSettings`, `setDesktopWindowBehaviorSettings`, `getDesktopWindowBehaviorPendingRestart`, `desktopAppRelaunch`, the theme file members (`pickThemeLocalFiles`, `readThemeLocalFiles`, `clearThemeLocalFiles`, `importThemeDirectory`, `pickThemeLinkedFiles`, `watchThemeLinkedFiles`, `onThemeLinkedFileChange`, `importThemeFolder`, `watchThemeFolders`, `removeThemeFolder`, `onThemeFolderChange`, `themeFolderWatch`), the voice background members (`cacheVoiceBackgroundMedia`, `readVoiceBackgroundMedia`, `deleteVoiceBackgroundMedia`), `getDesktopTroubleshootingSettings`, `setDesktopDisableHardwareAcceleration`, `setDesktopDisableModuleUpdates`, `getStreamerModeCaptureAppStatus`, `shouldPlayNotificationSound`, `onSpellcheckEngineResolved`, `spellcheckGetBundledDictionaries`, `globalKeyHookRegister`, `globalKeyHookUnregister`, `globalKeyHookUnregisterAll`, `onGlobalKeybindTriggered`, `linuxEvdevStatus`, `globalShortcuts`, `getInputMonitoringPermissionStatus`, `requestInputMonitoringPermission`, `getScreenRecordingPermissionStatus`, `requestScreenRecordingPermission`, `onDisplayMediaRequested`, `getAccessibilitySupportEnabled`, `getSystemLocale`, `onAccessibilitySupportChanged`, `getLinuxAppearance`, `setPrebootTheme`, `onLinuxAppearanceChanged`, `onZoomIn`, `onZoomOut`, `onZoomReset`, `onOpenSettings`, `setTrayRuntimeState`, `setDirectMessagesAvailable`, `acquireStreamingPriority`, `releaseStreamingPriority`, `getStreamingPriorityDiagnostics`, `onTrayAction`, `clipboardWriteText`, `clipboardReadText`, `clipboardWriteFile`, `pasteFromClipboard`, `setBadgeCount`, `setUnreadBadge`, `setNativeLocale`, `flashFrame`, `stopFlashFrame`, `setTaskbarProgress`, `onJumpListNewDm`, `spellcheckReplaceMisspelling`, `spellcheckAddWordToDictionary`, `onWindowLiveResizeChange`, `onWindowMaximizeChange`, `windowIsMaximized`, `windowIsShown`, `onWindowShownChange`, `popoutSetAlwaysOnTop`, `popoutFocus`, `cssEditorWindow`, `openVoiceDebugEventSinkPopout`, `appendVoiceDebugEventSinkEntries`, `setVoiceDebugEventSinkStatsHtml`, `windowMinimize`, `windowMaximize`, `windowClose`, the download manager members (`onDownloadsChanged`, `downloadsList`, `downloadCancel`, `downloadOpen`, `downloadReveal`, `downloadDismiss`, `downloadsClear`), the passkey members (`passkeyIsSupported`, `passkeySupportsPhone`, `passkeyRegister`, `passkeyAuthenticate`), `virtmic`, `nativeAudio`, `nativeScreenCapture`, `capabilities`, `desktopAccounts`, `desktopStorage`, `desktopKnownInstances`, `desktopHandoff`, `otherPlatformTemplate`, `voiceEngine`, `desktopRuntimeConfig`, `desktopLegacyHarvest`, `desktopModules`, `desktopUpdate`, `reportLastRoute`, `setApiAttachmentAuthorization`, `reportInstanceProductName`, `notifyFirstContentPainted`, `localAppUpload`, `localApp`, `nativeGatewayTransport`, `accountEngine`, `bootState`.

That is about 150 members. Many are objects with their own methods, for example `DesktopStorageAPI` with 11 methods (`packages/desktop_ipc/src/StorageContract.ts:107-118`) and `DesktopRuntimeConfigAPI` with 9 (`packages/desktop_ipc/src/LocalAppRuntimeContract.ts:86-96`).

### 2.3 Members touched from boot to the first channel view, if `window.electron` is defined

This list was built by tracing `fluxer_app/src/index.tsx` -> `indexMain.tsx` -> `app/AppBootstrap.tsx` and the hooks the signed-in `App` mounts. Static reading can miss some calls. Treat it as a minimum.

| Member | Where (boot step) | Minimal stub so the client goes on |
|---|---|---|
| `platform` | many, for example `NativeUtils.ts:60-75` | `'win32'` |
| `buildChannel` | `NativeUtils.ts:30-32` | `'stable'` |
| `capabilities` | `fluxer_app/src/features/platform/state/DesktopStoreAccess.ts:16-23`, `fluxer_app/src/features/auth/flow/auth_login_core/AuthLoginInstanceStep.tsx:16` | leave `undefined`, or `{appStore: false, gatewaySocket: false, youtubeNoCookie: false}` |
| `desktopStorage` | `AppStorageDesktopAuthority.ts:68-72` (startAppStorage, `indexMain.tsx:51`); `SessionCredentialMirror.ts:62, 150` | `undefined` (the web backend is used) |
| `desktopAccounts` | `AppStorageDesktopAuthority.ts:119-121`, only when the desktop store claims authority | `undefined` |
| `desktopLegacyHarvest` | `AppStorageDesktopAuthority.ts:158`, `LegacyOriginHarvestSource.ts:9` | `undefined` |
| `bootState` | `fluxer_app/src/features/boot_state/BootStateBridge.ts:35` | `undefined` |
| `notifyFirstContentPainted` | `fluxer_app/src/features/boot_state/BootDomFrame.ts:208-210` | `undefined` or no-op |
| `reportInstanceProductName` | `fluxer_app/src/features/app/state/RuntimeConfigEffects.ts:51-69` | `undefined` |
| `desktopRuntimeConfig.initialInput` | sign-in screen, `AuthRuntimeTargetBoundary.tsx:175-187` | Required. Must return the instance URL string, for example `'https://relay-app.app'`. If the member is missing, the sign-in screen shows an error. |
| `desktopKnownInstances`, `localDevelopmentInstanceUrl` | instance picker, `fluxer_app/src/features/auth/flow/instance_selector/InstanceDirectoryStorage.ts:86, 102` | `undefined` |
| `desktopHandoff` | browser login handoff, `fluxer_app/src/features/auth/flow/browser_handoff/BrowserLoginHandoffTransport.ts:122` | `undefined` (unverified whether the login page offers "sign in with browser" anyway) |
| `onUpdaterEvent` | Updater constructor and `subscribeToNativeEvents`, `fluxer_app/src/features/app/state/Updater.ts:169-171, 380-392` | Required. `() => () => {}` |
| `updaterCheck` | `Updater.ts:539` (background checks) | `async () => {}` |
| `getInitialDeepLink`, `onDeepLink` | `fluxer_app/src/features/navigation/utils/DeepLinkUtils.ts:217, 224`, called from `fluxer_app/src/features/app/hooks/useAppPlatformBridges.ts:25-27` | `async () => null`, `() => () => {}` |
| `autostartIsInitialized`, `autostartMarkInitialized`, `autostartEnable`, `getDesktopInfo` | `fluxer_app/src/features/platform/utils/Autostart.ts:45-60`, called from `useAppPlatformBridges.ts:19-24` | `async () => true`, `async () => {}`, `async () => {}`, `async () => ({...})`. Return `true` from `autostartIsInitialized` so it never turns autostart on. |
| `getDesktopWindowBehaviorSettings` | `fluxer_app/src/features/ui/utils/DesktopWindowBehaviorUtils.ts:41-43` | `undefined` |
| `setNativeLocale` | `fluxer_app/src/features/platform/utils/DesktopLocaleBridge.ts:868-870` | `undefined` |
| `onJumpListNewDm`, `setDirectMessagesAvailable` | `fluxer_app/src/features/platform/utils/DesktopJumpListBridge.ts:13-19` | `undefined` |
| `getAccessibilitySupportEnabled` | `fluxer_app/src/features/accessibility/state/ScreenReader.ts:20-23` | `undefined` |
| `getSystemLocale` | `fluxer_app/src/features/i18n/state/SystemLocale.ts:21-24` | `undefined` |
| `onZoomIn`, `onZoomOut`, `onZoomReset`, `onOpenSettings` | `fluxer_app/src/features/app/hooks/useDesktopElectronBridges.tsx:35-38` | `undefined` |
| `setTrayRuntimeState`, `onTrayAction` | `fluxer_app/src/features/platform/utils/DesktopTrayBridge.ts:69` | `undefined` |
| `setPrebootTheme`, `getLinuxAppearance` | `fluxer_app/src/features/theme/state/Theme.ts:42, 114` | `undefined` |
| `onWindowMaximizeChange`, `windowIsMaximized`, `windowMinimize`, `windowMaximize`, `windowClose` | `fluxer_app/src/features/app/components/layout/NativeWindowControls.tsx:64-66` (custom title bar) | Needed only if Fluxer draws its own title bar. Unverified when it does. |
| `onWindowShownChange`, `windowIsShown` | `fluxer_app/src/features/window/hooks/useWindowEventListeners.ts:39-41` | `undefined` |
| `setUnreadBadge`, `setBadgeCount` | `fluxer_app/src/features/app/components/AppNotificationBadge.ts:53-56` | `undefined` |
| `onNotificationClick` | `fluxer_app/src/features/notification/utils/NotificationUtils.ts:57` | Required. `() => () => {}` |
| `onSpellcheckStateChanged`, `spellcheckSetState` | `fluxer_app/src/features/messaging/state/Spellcheck.ts:92, 141` | Required. `() => () => {}` and `async (s) => ({enabled: false, ...s})` |
| `onTextareaContextMenu` | `fluxer_app/src/features/ui/hooks/useTextInputContextMenu.tsx:181-198` (composer) | `() => () => {}` |
| `globalKeyHookStart`, `onGlobalKeyEvent`, `globalShortcuts` | `fluxer_app/src/app/keybindings/KeybindManager.ts:668, 1440-1448`, `fluxer_app/src/features/input/state/GlobalShortcuts.ts:92` | `async () => false`, `undefined` |
| `accountEngine` | `fluxer_app/src/features/account_engine/state/AccountEngineClient.ts:12-15` | `undefined` (used only when `isAvailable === true`) |
| `setApiAttachmentAuthorization` | `fluxer_app/src/features/messaging/state/ApiAttachmentDesktopAuthorization.ts:41`, started by `fluxer_app/src/app/SetupHttp.ts:11` | `undefined` |
| `reportLastRoute` | `fluxer_app/src/features/navigation/hooks/useLastLocationPersistence.ts:21` | `undefined` |
| `desktopModules.confirmLaunch` | `fluxer_app/src/indexMain.tsx:56-64` | `undefined` |
| `nativeGatewayTransport` | `GatewayWireTransport.ts:763-776` | Ignored outside `fluxer-app://app`, see 1.1 |
| GPU encoder probe (`getGpuInfo` and others) | `fluxer_app/src/features/gateway/events/AccountReadyWork.ts:47-53`, after READY | `undefined` |

### 2.4 Members that can stay undefined or no-op in stage 1

Everything not marked "Required" in 2.3, plus all voice, screen share, audio capture, theme file, download manager, passkey, clipboard, popout, CSS editor, troubleshooting, tray, jump list, updater download or install, `virtmic`, `nativeAudio`, `nativeScreenCapture`, `voiceEngine`, `otherPlatformTemplate`, `localAppUpload` and `localApp` members. Optional members are almost always guarded with `?.` or `typeof ... === 'function'` in the call sites listed above.

### 2.5 Recommendation: no `window.electron` in stage 1

The surface is large, and defining it turns on desktop paths that Relay cannot satisfy cheaply:
- The sign-in screen needs `desktopRuntimeConfig` and then uses an instance picker policy (`AuthRuntimeTargetBoundary.tsx:222-239, 310-344`). The plain browser path uses `AuthRuntimeTarget.forFixedInstance` (`AuthRuntimeTargetBoundary.tsx:241-258`) and hides the instance step (`AuthLoginLayout.tsx:458`).
- `requiresSelfHostedSetup()` is skipped in Electron mode only (`fluxer_app/src/features/app/state/RuntimeConfig.ts:891-899`). In browser mode the bridge must report `app_public.setup.configured: true` instead (see section 3).
- The one member the plan wanted, `nativeGatewayTransport`, is ignored anyway (1.1).

Running as a plain browser document is the safer stage 1 path. What the client loses then:
- Native notifications. It uses the web `Notification` API instead; whether WebView2 shows these was not checked.
- Tray, badge, jump list, autostart, global shortcuts, the native updater, the download manager, native spellcheck and the context menu bridge.
- Native screen share and audio capture.
- Desktop module downloads.
- The desktop boot state snapshot.
- Window controls. The OS title bar is used.

The web path also tries to register `/sw.js` (`Register.ts:89-124`). A desktop renderer build does not emit it, so registration fails and is logged. Service workers on a WebView2 custom scheme are not expected to work anyway (unverified).

Gateway in browser mode: inject an init script that defines a `WebSocket` replacement before page scripts run. It matters that it runs first, because `fluxer_app/inline_scripts/preboot-gateway.js:13-67` may open a socket before the bundle loads. The client uses only `binaryType`, `readyState`, `WebSocket.OPEN`, `send`, `close`, and `addEventListener`/`removeEventListener` for `open`, `message`, `close` and `error` (`GatewayWireTransport.ts:189-240`). Text frames are accepted even when the URL asks for `compress=zstd-stream` (`fluxer_app/src/features/gateway/transport/GatewaySocket.ts:915-935`). So the bridge can send plain JSON text. The URL carries `v`, `encoding=json`, `compress` and `stream=1` (`GatewaySocket.ts:1495-1506`). Fluxer hard-codes compression to `zstd-stream` (`fluxer_app/src/features/gateway/transport/PooledGatewayConnection.ts:469`); Relay's patch `foundation/004` makes it `none`.

## 3. Instance and endpoints at boot, and where accounts are stored

### 3.1 How the browser document finds its instance

- `installRuntimeConfigEffects()` (`indexMain.tsx:39`) points the REST client at the active snapshot: `baseUrl = RuntimeConfig.transportApiEndpoint`, `apiVersion = snapshot.apiCodeVersion` (`fluxer_app/src/features/app/state/RuntimeConfigEffects.ts:15-38`).
- Signed out, the boot calls `RuntimeConfig.resolveEndpoint({input: window.location.origin})` and applies the result (`AppBootstrap.tsx:168-187, 304-308`). The sign-in boundary does the same with `browserAuthDocumentOrigin()` (`AuthRuntimeTargetBoundary.tsx:152-173`).
- Discovery candidates for input `https://relay-app.app`, in this order (`packages/instance_bootstrap/src/Discovery.ts:262-281`):
  1. `https://relay-app.app/.well-known/fluxer`
  2. the carried path, if any, plus `/.well-known/fluxer`
  3. `https://relay-app.app/api/.well-known/fluxer`
- The discovery request uses `fetch` with `redirect: 'error'`, `credentials: 'omit'` and `cache: 'no-store'`. It needs status 200 and a JSON content type (`Discovery.ts:337-372`).
- Discovery must declare `endpoints.api` and `endpoints.api_client` on the same origin as the URL it was served from (`Discovery.ts:434-445`).
- Required parts of the document:
  - `endpoints.api`: absolute `http(s)`. `endpoints.gateway`: `ws(s)` (`Discovery.ts:536-548`).
  - `api_client`, `api_public`, `media`, `static_cdn`, `marketing`, `admin`, `invite`, `gift`, `webapp` must be present (`packages/instance_bootstrap/src/ClientRuntimeDiscovery.ts:100-122`). `webapp` must have no path (`packages/instance_bootstrap/src/EndpointNormalization.ts:25-29`).
  - Feature flags `voice_enabled`, `stripe_enabled`, `self_hosted`, `presigned_attachment_uploads` and `emails_enabled` are required booleans (`ClientRuntimeDiscovery.ts:128-142`).
  - `push.public_vapid_key` must be present and may be null (`ClientRuntimeDiscovery.ts` `projectPush`, right after line 142).
- The client's REST base is `endpoints.api_client`, not `api` (`ClientRuntimeDiscovery.ts:104`).
- `api_code_version` must be a positive integer of at least `API_CODE_VERSION = 1` (`packages/constants/src/AppConstants.ts:3`, `RuntimeConfig.ts:774-783`).
- `codename` must be absent or `"tungsten"`; anything else throws "requires newer client" (`Discovery.ts:522-534`).
- Optional: if the document has `<meta name="fluxer-api-origin" content="self">`, the client uses `<origin>/api` as the API endpoint (`fluxer_app/src/features/app/state/InstanceSnapshotStore.ts:147-163, 180-198`). This is not needed if discovery declares `https://relay-app.app/api` itself.

What a host must provide so the client starts pointed at one fixed instance, with no instance picker:
1. No `window.electron`.
2. The page served from an `https` origin (for example `https://relay-app.app/`) that also serves `GET /.well-known/fluxer`.
3. In that document: `endpoints.api = endpoints.api_client = "https://relay-app.app/api"`, and `endpoints.gateway = "wss://relay-app.app/gateway"` (any `ws(s)` URL the WebSocket shim recognises). Every other required endpoint is an `https://relay-app.app/...` URL, with `webapp = "https://relay-app.app"`.
4. `features.self_hosted: true` plus `app_public.setup.configured: true`, or the self-hosted setup screen can appear (`RuntimeConfig.ts:891-899`).

### 3.2 The desktop path, for reference

In Electron mode the sign-in boundary reads `desktopRuntimeConfig.initialInput()` and resolves it (`AuthRuntimeTargetBoundary.tsx:175-187`). In local app mode every activation runs `prepare`, `commit` and `finalize` through `desktopRuntimeConfig` (`LocalAppRuntimeContract.ts:3-96`, `DesktopRuntimeTransaction.ts:66-260`).

### 3.3 Where accounts and tokens live (browser mode)

- Active pointer and credential mirror: protected `localStorage` keys `fluxer:auth:active-account-key`, `token` and `userId` (`fluxer_app/src/features/platform/state/auth_session/AuthSessionStorage.ts:3-7`, `SessionCredentialMirror.ts:123-145`).
- Account records: IndexedDB database `FluxerAccounts`, version 2, store `accounts`, key path `userId` (`fluxer_app/src/features/auth/state/BrowserAccountStorageRepository.ts:35-37, 406-424`). There is a fallback `localStorage` key `fluxer:accounts:fallback` (`fluxer_app/src/features/auth/state/BrowserAccountFallbackStore.ts:8`).
- Each stored account holds its full instance snapshot as `instance` (`fluxer_app/src/features/platform/state/auth_session/AuthSessionLifecycle.ts:196-205`).
- In production the page deletes `window.localStorage`, `sessionStorage`, `indexedDB` and `caches` after capturing them (`fluxer_app/src/features/platform/state/ProtectedWebStorage.ts:61-73`). An init script that runs earlier still sees them.
- Desktop alternative: `desktopStorage` (`StorageContract.ts:107-118`) and `desktopAccounts` (`packages/desktop_ipc/src/AccountContract.ts:66-73`). These are used only when `desktopStorage.getStatus()` is available and the marker `legacy_import.authority` equals `committed.v1` (`StorageContract.ts:26-30`, `AppStorageDesktopAuthority.ts:68-155`). If they are absent, the web backend is used (`fluxer_app/src/features/platform/state/AppStorageBootstrap.ts:29-46`).

## 4. The HTTP layer

- Module: `fluxer_app/src/features/platform/transport/RestTransport.ts`, singleton `http` (`RestTransport.ts:1116`). It uses `XMLHttpRequest`, not `fetch` (`RestTransport.ts:741-792`). Calls aimed at a given instance go through `instanceRequest` (`InstanceHTTP.ts:107-132`).
- URL: `${baseUrl}/v${apiVersion}${path}` (`RestTransport.ts:494-515`). With the discovery above that is `https://relay-app.app/api/v1/auth/login`.
- Headers (`RestTransport.ts:602-623`):
  - Same origin only: `X-Fluxer-Features: view_channel_members_permission,channel_threads,stage_channels,polls`, `X-Fluxer-Capabilities: guild_visits,gift_links`, `Authorization: <token>`. The token is sent raw, with no `Bearer` prefix. `x-fluxer-sudo-mode-jwt` is added when sudo is active.
  - Always: `Content-Type` inferred from the body, and `X-Audit-Log-Reason` if a reason is set.
  - Auth calls add `Accept-Language` (`fluxer_app/src/features/auth/commands/AuthenticationCommands.ts:34-37`).
  - There is no super-properties header (`packages/constants/src/Headers.ts:3-27`).
- Off-origin API base: `Authorization` is withheld and a warning is logged (`RestTransport.ts:460-465, 547-557`). So a custom scheme API can work only on the page's own origin. A different origin would also need CORS from the scheme handler; this code adds no CORS-specific handling.
- Error body: `{code: string, message: string, errors?: [{path, code?, message}]}` (`packages/schema/src/domains/common/ErrorSchemas.ts:6-18`). The client reads `code` and `message` (`RestTransport.ts` `extractCode` and `extractMessage`, around lines 932-941). Sudo detection reads `errors[].path` or `errors[].field` (`RestTransport.ts:367-393`).
- Rate limits: on status 429 the client reads the `retry-after` header in seconds and `x-ratelimit-reset-after` in milliseconds, records pacing per `"METHOD path"`, and fails at once in the default `strict` mode (`RestTransport.ts:861-863, 898-915`). The throttled body is `ErrorResponse` plus `retry_after` and `global` (`ErrorSchemas.ts:22-29`). Statuses 502, 504, 507, 522, 523, 524, 598 and 599, and network errors, are retried with backoff (`RestTransport.ts:46, 857-871`).
- Calls through the electron API instead of HTTP: none for REST in browser mode. In local app mode, upload progress uses `localAppUpload.subscribe` (`RestTransport.ts:700-739`). Discovery uses `fetch` (`Discovery.ts:340`). The region lookup uses `fetch(<transportApiEndpoint>/ip)` (`fluxer_app/src/features/app/state/GeoIP.ts:175`). The web updater fetches `/version.json` from the page origin (`Updater.ts:71, 559`).

## 5. Sign-in flow as REST calls

Order, from pressing "log in" with an identifier and password on a fixed-instance browser document:

1. Before the form, at boot: `GET /.well-known/fluxer` (section 3.1).
2. `POST /api/v1/auth/login` (`AuthenticationCommands.ts:297-319`, path `fluxer_app/src/features/app/constants/Endpoints.ts:11`). The request goes through `instanceRequest`, so `Authorization` is not sent. It carries `Accept-Language`.
   - Request body (`AuthenticationCommands.ts:218-228`, schema `packages/schema/src/domains/auth/AuthSchemas.ts:81-112`):
     - `email`: optional string, or `login`: optional string, 1 to 320 characters. Exactly one is sent: `login` on username instances or identifier-first, otherwise `email`.
     - `password`: required string.
     - `invite_code`: optional, nullable.
   - Success response `AuthTokenWithUserIdResponse` (`AuthSchemas.ts:211-222`):
     - `token`: string.
     - `user_id`: snowflake string.
     - `user`: `UserPartialResponse` (`packages/schema/src/domains/user/UserResponseSchemas.ts:54-74`), with `id`, `username`, `discriminator`, `global_name` (nullable), `avatar` (nullable), `avatar_color` (nullable int), `flags` (int), and optional `bot`, `system` and `mention_flags`.
     - `device_proof`: optional.
   - MFA response (`AuthSchemas.ts:229-236`): `mfa: true`, `ticket`, `allowed_methods`, `totp`, `webauthn`, `backup_codes`. Then `POST /auth/login/mfa/totp` with `{code, ticket, invite_code?}` (`AuthenticationCommands.ts:230-236`).
   - IP authorization: status 403 with code `IP_AUTHORIZATION_REQUIRED` (`AuthenticationCommands.ts:275-284`).
3. `completeLogin` -> `Accounts.switchToNewAccount` -> `SessionManager.login` (`AuthenticationCommands.ts:822-834`, `fluxer_app/src/features/auth/state/Accounts.ts:279-304`, `AuthSessionLifecycle.ts:170-230`). This writes the localStorage mirror and the IndexedDB record and commits the runtime. No REST call was found on this path. `GET /users/@me` with `Authorization: <token>` is used only to validate a stored token on account switch (`fluxer_app/src/features/platform/state/AuthSession.ts:512-531`, `AuthSessionLifecycle.ts:130-145`).
4. The signed-in app loads and the gateway connects: `wss://.../gateway?v=1&encoding=json&compress=zstd-stream&stream=1`, then HELLO (op 10), IDENTIFY (op 2, `token` plus `properties`, `GatewaySocket.ts:1165-1195`) and READY (`fluxer_app/src/features/gateway/events/GatewayReady.ts:105-205`). User settings and guilds come in READY, not over REST.
5. After READY (`AccountReadyWork.ts:12-54`), best effort. Errors are only logged.
   - `GET /experiments` (`fluxer_app/src/features/experiment/state/ExperimentAssignments.ts:19, 220`)
   - `GET /premium/state` (`fluxer_app/src/features/premium/commands/PremiumCommands.ts:106-112`, `Endpoints.ts:164`)
   - Operator Pass loading, only when not `self_hosted` (`fluxer_app/src/features/premium/utils/OperatorPassUtils.ts:44-46`)
   - Own profile badges (`fluxer_app/src/features/user/commands/OwnProfileBadgesCommands.ts`; the exact path was not traced)
   - `GET /users/@me/mfa/webauthn/migration` (`fluxer_app/src/features/auth/passkey_migration/PasskeyMigration.ts:32`)
   - Legacy shared content review (path not traced)

### 5.1 Handing the client an already authenticated session

There is no public "inject token" hook in browser mode. What exists:
- Account handoff fragment: `/channels/@me#handoff=<43 chars [A-Za-z0-9_-]>&nonce=<16 to 256 chars>&name=<text>` (`fluxer_app/src/features/auth/state/AccountHandoffCapture.ts:9-23, 51-73`). The start page then calls `POST /auth/register/handoff/redeem` with `{handoff_code, nonce, consent, global_name}` and `auth: 'none'`, and receives a token response (`fluxer_app/src/features/auth/commands/AccountEntryCommands.ts:170-192`, `Endpoints.ts:22`). It is a registration handoff: the start page asks for a display name and consent first (`fluxer_app/src/features/auth/components/pages/StartPage.tsx:128`). It is usable only if the bridge accepts any handoff code. Even then, a form is shown.
- Pre-seeding storage from the init script: write the localStorage mirror keys and an IndexedDB `FluxerAccounts.accounts` record. A `legacy-credential` pointer (only `token` and `userId` in localStorage) resolves only if a matching IndexedDB record exists (`SessionCredentialMirror.ts:86-120`, `fluxer_app/src/features/platform/state/auth_session/AuthSessionStoredAccountResolver.ts:262-294`). The record must hold a full instance snapshot. This is possible but fragile across Fluxer versions.
- Desktop authority: provide `desktopStorage` and `desktopAccounts` with the `committed.v1` authority marker, and have the host own the account store (`AppStorageDesktopAuthority.ts:68-155`). This needs Electron mode, which section 2.5 advises against for stage 1.

Simplest stage 1 path: show Fluxer's sign-in form once, and let `POST /auth/login` map to Relay's sign-in. The WebView2 profile keeps localStorage and IndexedDB, so later starts restore the session without the form. Whether the profile folder persists depends on how `relay-web` configures WebView2's user data folder; this was not checked.

## 6. Message history and the first guild and channel view

`GET /api/v1/channels/{channel_id}/messages` (`fluxer_app/src/features/messaging/commands/MessageCommands.tsx:287-299`, `Endpoints.ts:75`):
- Query: `limit` (1 to 100, default 50), `before`, `after`, `around` (snowflakes). Null values are dropped (`packages/schema/src/domains/message/MessageRequestSchemas.ts:404-411`, `RestTransport.ts:506-513`). The client sends `retries: 2`.
- Response: a JSON array of `MessageResponseSchema`, newest first (`packages/schema/src/domains/message/MessageResponseSchemas.ts:123-178, 243`; newest-first is implied by `newestFetchedMessageId = messages[0]?.id`, `MessageCommands.tsx:316`).
  - Required: `id`, `channel_id`, `author` (`UserPartialResponse`), `type` (int), `flags` (int), `content`, `timestamp` (ISO 8601), `pinned`, `mention_everyone`, `tts`, `mentions` (array of `UserPartialResponse`), `mention_roles` (array of strings).
  - Optional or nullish: `webhook_id`, `edited_timestamp`, `mention_channels`, `users`, `embeds`, `poll`, `attachments`, `stickers`, `reactions`, `message_reference`, `message_snapshots`, `nonce`, `call`, `thread`, `referenced_message`. For `referenced_message`, a missing key means "no reply" and `null` means "reply target gone" (`MessageResponseSchemas.ts:174-178`).

Other traffic when a guild and a channel are first opened:
- Gateway, not REST: guild sync through `LAZY_REQUEST` (op 14) and member hydration for message authors through `REQUEST_GUILD_MEMBERS` (op 8) (`fluxer_app/src/features/member/state/GuildMembers.ts:375-495, 522-560`, `GatewaySocket.ts:677-705`, opcodes `packages/constants/src/GatewayConstants.ts:6-23`).
- `POST /api/v1/read-states/ack` with `{read_states: [...]}` (`fluxer_app/src/features/read_state/state/ReadStates.ts:1073-1077`).
- On interaction only: `POST /channels/{id}/typing` (`Endpoints.ts:101`), `GET /users/{id}/profile` (`Endpoints.ts:271`), `GET /channels/{id}/messages/pins` (`Endpoints.ts:99`).
- The complete list needs a running client (section 8).

## 7. Fluxer screens and features to hide for Relay, and the switches that exist

| Feature | Switch in discovery (`packages/schema/src/domains/instance/InstanceSchemas.ts`) | Note |
|---|---|---|
| Premium (Plutonium), perks, gifts | `features.premium_enabled: false` (:268). Defaults to `!self_hosted` (`ClientRuntimeDiscovery.ts:137`). | `GET /premium/state` still runs after READY (5.5). |
| Purchases through Stripe | `features.stripe_enabled: false` (:267), `stripe_serviceable: false` (:271) | |
| Operator Pass | `features.self_hosted: true` (:274), via `isOperatorPassAvailable` (`OperatorPassUtils.ts:44-46`) | |
| Explore and community discovery | `features.discovery_enabled: false` (:282), or `community.single_community: true` (`fluxer_app/src/features/app/utils/DiscoveryFeatures.ts:12-18`) | |
| Voice, video, stage | `features.voice_enabled: false` (:266) | Required boolean |
| GIF picker (Fluxer server proxy) | `services.gif_enabled: false` (:406), and the `gif` block | |
| YouTube enrichment | `services.youtube_enabled: false` (:407) | |
| Profile connections, Bluesky | `services.bluesky_enabled: false` (:408), `connection_providers: []` (:409) | |
| Registration, instant accounts | `registration.mode: 'closed'` (:362), `features.instant_accounts: false` (:302) | |
| Email flows (verify, reset, codes) | `features.emails_enabled: false`, `email_codes: false` | |
| SSO | `sso.available: false` (`InstanceSsoSchema`) | |
| Direct messages, friends | `community.direct_messages_disabled` (:377), `friends_disabled` (:378) | Set only if Relay has no DMs in stage 1 |
| Creating communities | `community.guild_create_access: false` (:386) | |
| Desktop modules | `features.desktop_modules_enabled: false` (:286) | |
| Web push | `push.public_vapid_key: null` (:421) | |
| Status page polling | `app_public.branding.status_page_instatus: false`, `status_page_url: null` (`fluxer_app/src/features/user/state/StatusPage.ts:120, 282-285`) | |
| Self-hosted setup wizard | `app_public.setup.configured: true` (`RuntimeConfig.ts:891-899`) | Must be set |
| Domain migration | omit `domain_migration` (`fluxer_app/src/features/app/domain_migration/DomainMigrationCore.ts:78-90`) | |
| Instance notice, guild badges | `notice: null`, omit `guild_badges` | |

No discovery switch was found for: experiments (`GET /experiments`), the passkey migration check, the developer portal and OAuth applications, theme sharing links (`themeLinkBases`, `AppBootstrap.tsx:229-236`), or the gift link parser, which still loads (`AppBootstrap.tsx:230`). For these, the bridge answers 404 or an empty result, or Relay patches the UI.

## 8. Unknowns that need a running client

1. The exact origin `wry` 0.57 gives on Windows, and whether `with_https_scheme(true)` produces a secure context in WebView2. Check `location.origin` and `isSecureContext`.
2. Whether WebView2 passes `XMLHttpRequest` bodies and all custom headers (`Authorization`, `X-Fluxer-*`) through `WebResourceRequested` for an `https://relay-app.app` page.
3. Whether a page-level `WebSocket` replacement is enough. The preboot socket path (`preboot-gateway.js`) and `takePrebootGatewaySocket` must both get the shim.
4. The full list of REST calls during boot and on opening a guild and a channel. Log every path the bridge receives.
5. Whether a desktop renderer build in browser mode loads CJK fonts, code grammars and wasm correctly without `desktopModules`. Also which Content-Security-Policy directives the bundle needs, since the plan's "no remote origin" CSP may need `wasm-unsafe-eval`, `blob:` and `worker-src` (not checked).
6. Whether the login page shows extra buttons (passkey, "sign in with browser", SSO) when the matching discovery flags are off.
7. Whether IndexedDB and localStorage persist across `relay-web` restarts in the chosen WebView2 user data folder, so that a second start skips the form.
8. Which READY fields are truly required for the first channel view. `GatewayReady.ts` reads many stores. Test with a minimal READY and watch for console errors.
9. Whether `codename: "tungsten"` or an absent codename (legacy) changes client behaviour beyond the check in `Discovery.ts:522-534`.
