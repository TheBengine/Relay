// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the user area, the bars, the hooks and the alerts ask of stores and controls that are not there yet.

use base::Id;
use state::User;
use std::rc::Rc;
use ui::components::BaseAvatar;
use ui::keybind_hint::KeyCombo;
use view::prelude::*;

// ---- people, status, names ----

/// features/platform/state/NetworkReachability.ts `online`
pub fn network_online() -> bool {
    true
}
/// features/presence/state/Presence.ts `getStatus`
pub fn presence_status(_user: Id) -> Str {
    Str::Static(base::constants::status_constants::status_types::ONLINE)
}
/// features/presence/state/Presence.ts `getCustomStatus`
pub fn has_custom_status(_user: Id) -> bool {
    false
}
/// features/user/utils/NicknameUtils.ts `getNickname` (own nickname, shortened while streaming)
pub fn nickname(user: &User) -> Str {
    user.display_name()
}
/// features/user/utils/NicknameUtils.ts `formatTagForStreamerMode`
pub fn tag_for_streamer_mode(user: &User) -> Str {
    user.tag()
}
/// features/user/state/UserSettings.ts `isPrivacySetupPending`
pub fn privacy_setup_pending() -> bool {
    false
}
/// features/user/state/Users.ts `currentUser`
pub fn current_user() -> Option<Rc<User>> {
    state::users().current_user_id().and_then(|id| state::users().get_user(id))
}

// ---- keys ----

/// features/input/state/InputKeybind.ts `getByAction(action).combo`
pub fn shortcut(_action: &'static str) -> Option<KeyCombo> {
    None
}
/// features/input/state/InputKeybind.ts `isPushToTalkEffective`
pub fn push_to_talk_effective() -> bool {
    false
}
/// features/input/state/InputKeybind.ts `isPushToMuteEffective`
pub fn push_to_mute_effective() -> bool {
    false
}
/// features/input/state/InputKeybind.ts `pushToMuteHeld`
pub fn push_to_mute_held() -> bool {
    false
}
/// features/input/utils/PushToTalkHint.ts `getPushToTalkHint`: how the push-to-talk key is called
pub fn push_to_talk_key() -> Option<Str> {
    None
}

// ---- controls ----

/// features/ui/hooks/usePopout.ts `isOpen`
pub fn popout_open(_unique_id: &'static str) -> bool {
    false
}
/// features/app/hooks/useContextMenuHoverState.ts: is a context menu open that was asked for on this element?
pub fn use_context_menu_hover_state(_element: Ref<Option<HtmlElement>>) -> bool {
    false
}
/// features/ui/commands/ContextMenuCommands.ts `openFromEvent`; `render` gets what closes the menu
pub fn open_context_menu(event: &MouseEvent, _render: impl Fn(Callback<()>) -> Node + 'static) {
    event.prevent_default();
    event.stop_propagation();
}

/// features/ui/popover/PopoverPopout.tsx `Popout`: gives its child what a closed one gives.
#[component]
pub fn Popout(
    children: Node,
    unique_id: &'static str,
    render: Callback<(), Node>,
    container_class: Option<Str>,
    #[default("top")] position: &'static str,
    offset_main_axis: f64,
    #[rest] rest: Attrs,
) -> Node {
    let _ = (render, container_class, position, offset_main_axis, rest);
    children.only().with_attrs(Attrs::new().set("aria-expanded", popout_open(unique_id).to_string()).set("aria-haspopup", "true"))
}

/// features/ui/components/StatusAwareAvatar.tsx: the avatar with the status of the person
#[component]
pub fn StatusAwareAvatar(user: Rc<User>, size: f64, status: Option<Str>) -> Node {
    let status = status.unwrap_or_else(|| presence_status(user.id));
    jsx! { <BaseAvatar size={size} avatar_url={""} status={status} data-flx="ui.status-aware-avatar.avatar" /> }
}

/// features/ui/components/NotificationDot.tsx
#[component]
pub fn NotificationDot(class_name: Option<Str>, #[rest] rest: Attrs) -> Node {
    jsx! { <span className={cx![css::NotificationDot::dot, class_name]} aria-hidden="true" data-flx="ui.notification-dot.dot" {..rest} /> }
}

/// features/channel/components/ChannelTyping.tsx `Typing`
#[component]
pub fn Typing(class_name: Option<Str>, #[default(40.0)] size: f64, #[default("var(--typing-indicator-color, var(--text-chat))")] color: Str) -> Node {
    use css::Typing as styles;
    let scale = size / 40.0;
    let rem = ui::theme::rem_from_px;
    jsx! {
        <svg x={3.75 * scale} y={7.5 * scale} width={rem(17.5 * scale)} height={rem(5.0 * scale)} viewBox="0 0 20 5"
            className={class_name} style={style! { "color" => color.clone() }} role="img"
            aria-label={base::tr!("Typing indicator")} data-flx="channel.typing.img">
            <circle cx="2.5" cy="2.5" r="2.5" className={styles::dot} fill={color.clone()} data-flx="channel.typing.dot" />
            <circle cx="8.75" cy="2.5" r="2.5" className={styles::dot} fill={color.clone()} data-flx="channel.typing.dot--2" />
            <circle cx={15} cy="2.5" r="2.5" className={styles::dot} fill={color} data-flx="channel.typing.dot--3" />
        </svg>
    }
}

// ---- layers ----

/// features/app/components/dialogs/Modals.tsx
#[component]
pub fn Modals() -> Node {
    Node::Empty
}
/// features/ui/popover/PopoverPopouts.tsx
#[component]
pub fn Popouts() -> Node {
    Node::Empty
}
/// features/ui/action_menu/ContextMenu.tsx
#[component]
pub fn ContextMenu() -> Node {
    Node::Empty
}
/// features/ui/toast/Toasts.tsx
#[component]
pub fn Toasts() -> Node {
    Node::Empty
}
/// features/voice/components/LazyVoiceComponents.tsx `LazyPiPOverlay` and `LazyVoicePopoutHost`, once voice runs
#[component]
pub fn VoiceOverlays() -> Node {
    Node::Empty
}
/// features/ui/state/LayerManager.ts `init`
pub fn start_layer_manager() {}
/// features/ui/commands/ToastCommands.ts `createToast` with type `info`
pub fn show_info_toast(text: Str, _timeout_ms: u32) {
    web::console::info_1(&text.as_str().into());
}
/// lib/overlay/OverlayContextMenu.tsx: opens `GuildMemberContextMenu` or `UserContextMenu`; `false` when nobody knows the person
pub fn open_person_context_menu(_event: &web::MouseEvent, user: Id, _guild: Option<Id>, _channel: Option<Id>) -> bool {
    let _known = state::users().get_user(user);
    false
}
/// features/ui/state/Modal.ts `hasModalOpen`
pub fn has_modal_open() -> bool {
    false
}
/// features/ui/state/Popout.ts `getPopouts().length > 0`
pub fn has_popouts_open() -> bool {
    false
}
/// features/ui/state/MediaViewer.ts `isOpen`
pub fn media_viewer_open() -> bool {
    false
}
/// features/search/state/QuickSwitcher.ts `getIsOpen`
pub fn quick_switcher_open() -> bool {
    false
}
/// features/platform/utils/ComponentBus.ts `FOCUS_TEXTAREA`, heard by the composer
pub fn focus_composer(enter_keyboard_mode: bool) {
    let composer = dom::document().query_selector("[data-channel-textarea]").ok().flatten();
    if let Some(composer) = composer.and_then(|composer| composer.dyn_into::<HtmlElement>().ok()) {
        let _ = composer.focus();
    }
    if enter_keyboard_mode {
        ui::state::keyboard_mode().enter(false);
    }
}

// ---- dialogs ----

/// features/ui/commands/ModalCommands.ts `push(modal(...))`
pub fn push_modal(_render: impl Fn() -> Node + 'static) {
    web::console::warn_1(&"dialogs cannot be opened yet".into());
}
/// features/ui/commands/ModalCommands.ts `pushToPortalHost`
pub fn push_modal_to_portal_host(render: impl Fn() -> Node + 'static, _portal_host: &HtmlElement) {
    push_modal(render);
}
/// features/app/components/dialogs/ConfirmModal.tsx
#[component]
pub fn ConfirmModal(
    title: Str,
    description: Node,
    primary_text: Option<Str>,
    secondary_text: Option<Str>,
    on_primary: Option<Callback<()>>,
    on_secondary: Option<Callback<()>>,
    #[rest] rest: Attrs,
) -> Node {
    let _ = (title, description, primary_text, secondary_text, on_primary, on_secondary, rest);
    Node::Empty
}
/// features/auth/commands/AuthenticationCommands.ts `logout`
pub fn logout() {
    web::console::warn_1(&"signing out is not there yet".into());
}

// ---- the bars ----

/// features/app/state/ClientReadiness.ts `isClientBooting`
pub fn client_booting() -> bool {
    false
}
/// features/app/state/ClientReadiness.ts `isClientReconnecting` (with it: `!Initialization.isReady`)
pub fn client_reconnecting() -> bool {
    !client_booting() && host::gateway::connection().interrupted.get()
}
/// features/app/state/Initialization.ts `hasError`
pub fn start_failed() -> bool {
    false
}
/// features/app/ConnectionRecovery.ts `retryStalledConnection`
pub fn retry_stalled_connection() {
    host::gateway::connection().start();
}

/// `InstanceNotice` of packages/schema/src/domains/instance/InstanceSchemas.ts
#[derive(Clone, PartialEq, Debug, Default)]
pub struct InstanceNotice {
    pub id: Str,
    pub message: Str,
    pub url: Option<Str>,
    pub starts_at: Option<Str>,
    pub ends_at: Option<Str>,
}
/// features/app/state/RuntimeConfig.ts `instanceNotice`
pub fn instance_notice() -> Option<InstanceNotice> {
    None
}
/// features/app/state/RuntimeConfig.ts `revalidateDiscovery`
pub fn revalidate_discovery() {}
/// features/app/state/RuntimeConfig.ts `productName`
pub fn product_name() -> Str {
    Str::Static("Relay")
}
/// features/messaging/utils/InAppLinkUtils.tsx `openInAppOrExternalUrl`
pub fn open_in_app_or_external_url(url: &str) {
    let _ = dom::window().open_with_url_and_target_and_features(url, "_blank", "noopener,noreferrer");
}

/// features/streamer_mode/state/StreamerMode.ts `shouldShowNagbar`
pub fn streamer_mode_shows_bar() -> bool {
    false
}
/// features/streamer_mode/state/StreamerMode.ts `dismissNagbar`
pub fn dismiss_streamer_mode_bar() {}
/// features/streamer_mode/state/StreamerMode.ts `disable`
pub fn disable_streamer_mode() {}

/// features/theme_settings/state/ThemeSettingsState.ts `customCssOff`
pub fn custom_css_off() -> bool {
    false
}
/// features/theme_settings/state/ThemeSettingsState.ts `setCustomCssOff`
pub fn set_custom_css_off(_off: bool) {}

/// features/theme/state/WindowsFont.ts `useFluxerSans || nagbarDismissed`
pub fn windows_font_settled() -> bool {
    true
}
/// features/theme/state/WindowsFont.ts `dismissNagbar`
pub fn dismiss_windows_font_bar() {}
/// UserSettingsModal on `advanced_settings`, at the row `advanced-windows-fluxer-sans`
pub fn open_windows_font_setting() {
    state::slots::OPEN_USER_SETTINGS.call(Some("advanced_settings"));
}

/// `EncoderInfo` of features/voice/state/SoftwareEncoderWarning.ts
#[derive(Clone, PartialEq, Debug)]
pub struct SoftwareCodec {
    pub codec: Option<Str>,
    pub decodes: bool,
}
/// features/voice/state/SoftwareEncoderWarning.ts `showWarning` and `encoderInfo`
pub fn software_encoder_warning() -> Option<SoftwareCodec> {
    None
}
/// features/voice/state/SoftwareEncoderWarning.ts `dismiss`
pub fn dismiss_software_encoder_warning() {}
/// features/voice/state/SoftwareEncoderWarning.ts `dismissForever`
pub fn dismiss_software_encoder_warning_forever() {}

/// `VoiceSessionRestoreSnapshot` of features/voice/state/VoiceSessionRestore.ts
#[derive(Clone, PartialEq, Debug)]
pub struct VoiceSnapshot {
    pub user: Id,
    pub guild: Option<Id>,
    pub channel: Id,
    pub self_video: bool,
    pub self_stream: bool,
    pub updated_at: f64,
}
/// features/voice/state/VoiceSessionRestore.ts `isHydrated`
pub fn voice_snapshot_read() -> bool {
    true
}
/// features/voice/state/VoiceSessionRestore.ts `getSnapshotForUser`
pub fn voice_snapshot(_user: Option<Id>) -> Option<VoiceSnapshot> {
    None
}
/// features/voice/state/VoiceSessionRestore.ts `clearSnapshot`
pub fn clear_voice_snapshot() {}
/// features/voice/engine/VoiceRuntime.ts `withEngine('session-restore', engine => engine.restoreVoiceSession(...))`
pub async fn restore_voice_session(_snapshot: VoiceSnapshot) -> Result<(), String> {
    Ok(())
}
/// features/voice/engine/VoiceRuntime.ts `connection.connecting`
pub fn voice_connecting() -> bool {
    false
}
/// features/channel/utils/ChannelUtils.ts `getDMDisplayName`
pub fn dm_display_name(channel: &state::Channel) -> Str {
    channel.name.clone().unwrap_or_default()
}

// ---- forms ----

/// What `useFormSubmit` needs of react-hook-form's `UseFormReturn` (features/app/hooks/useForm.ts).
pub trait SubmittedForm<T>: Copy + 'static {
    /// `clearErrors` for each field whose error has the type `server`.
    fn clear_server_errors(self);
    /// `handleSubmit` up to the call: the values when they are valid; counts as submitting from here on.
    fn begin(self) -> Option<T>;
    fn end(self);
    fn is_submitting(self) -> bool;
    /// lib/forms `handleError`: shows the server's errors at their fields; `path_map` renames them.
    fn handle_error(self, error: &host::http::Error, default_error_field: &'static str, path_map: &[(&'static str, &'static str)]);
}

// ---- features/ui/state/SidebarWidth.ts, whole ----

pub const SIDEBAR_WIDTH_MIN: f64 = 200.0;
pub const SIDEBAR_WIDTH_MAX: f64 = 480.0;
pub const SIDEBAR_WIDTH_DEFAULT: f64 = 320.0;

pub fn clamp_sidebar_width(value: f64) -> f64 {
    // `Math.round`
    (value + 0.5).floor().clamp(SIDEBAR_WIDTH_MIN, SIDEBAR_WIDTH_MAX)
}
fn parse_sidebar_width(value: Option<Str>) -> Option<f64> {
    value?.trim().parse::<f64>().ok().filter(|width| width.is_finite()).map(clamp_sidebar_width)
}
fn stored_sidebar_width() -> Option<f64> {
    parse_sidebar_width(host::storage::app().get(host::storage::keys::UI_SIDEBAR_WIDTH))
}

rx::store! {
    pub fn sidebar_width() -> SidebarWidth = SidebarWidth {
        width: Obs::new(stored_sidebar_width()),
        _outside: host::storage::app().on_change(|change| {
            if change.external && change.key.as_deref() == Some(host::storage::keys::UI_SIDEBAR_WIDTH) {
                sidebar_width().width.set(stored_sidebar_width());
            }
        }),
    };
}
pub struct SidebarWidth {
    width: Obs<Option<f64>>,
    _outside: host::Subscription,
}
impl SidebarWidth {
    pub fn width(&self) -> Option<f64> {
        self.width.get()
    }
    pub fn css_value(&self) -> Option<Str> {
        self.width().map(ui::theme::rem_from_px)
    }
    pub fn set_width(&self, width: f64, persist: bool) -> f64 {
        let clamped = clamp_sidebar_width(width);
        self.width.set(Some(clamped));
        if persist {
            host::storage::app().set(host::storage::keys::UI_SIDEBAR_WIDTH, clamped.to_string());
        }
        clamped
    }
    pub fn reset(&self) {
        self.width.set(None);
        host::storage::app().remove(host::storage::keys::UI_SIDEBAR_WIDTH);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_width() {
        let read = |text: &'static str| parse_sidebar_width(Some(text.into()));
        assert_eq!(parse_sidebar_width(None), None);
        assert_eq!((read(""), read("wide")), (None, None));
        assert_eq!((read("12"), read("333.5"), read("9000")), (Some(200.0), Some(334.0), Some(480.0)));
    }
}
