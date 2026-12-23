// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the user area, the bars, the hooks and the alerts ask of stores and controls that are not there yet.

use base::Id;
use state::input::keybind_commands::KeybindCommand;
use state::user::nickname_utils;
use state::slots::{VoiceCommand, VOICE_COMMAND, VOICE_CONNECTION};
use state::voice::voice_session_restore::voice_session_restore;
use state::User;
use std::rc::Rc;
use ui::commands::{context_menu_commands, modal_commands};
use ui::keybind_hint::KeyCombo;
use ui::state::context_menu::ContextMenuConfig;
use ui_base::theme::windows_font;
use view::prelude::*;

// ---- people, status, names ----

/// features/platform/state/NetworkReachability.ts `online`
pub fn network_online() -> bool {
    network_reachability().get()
}
rx::store! {
    fn network_reachability() -> Obs<bool> = {
        let page = dom::window();
        let online = Obs::new(page.navigator().on_line());
        let hear = |name: &'static str, now: bool| Listener::new(&page, name, move |_: web::Event| network_reachability().set(now)).forever();
        hear("online", true);
        hear("offline", false);
        online
    };
}
/// features/presence/state/Presence.ts `getStatus`
pub fn presence_status(user: Id) -> Str {
    state::presence().get_status(user)
}
/// features/presence/state/Presence.ts `getCustomStatus`
pub fn has_custom_status(user: Id) -> bool {
    state::presence().get_custom_status(user).is_some()
}
/// features/user/utils/NicknameUtils.ts `getNickname` (own nickname, shortened while streaming)
pub fn nickname(user: &User) -> Str {
    nickname_utils::get_nickname(user, None, None)
}
/// features/user/utils/NicknameUtils.ts `formatTagForStreamerMode`
pub fn tag_for_streamer_mode(user: &User) -> Str {
    nickname_utils::format_user_tag_for_streamer_mode(user)
}
/// features/user/state/UserSettings.ts `isPrivacySetupPending`
pub fn privacy_setup_pending() -> bool {
    state::user_settings().is_privacy_setup_pending()
}
/// features/user/state/Users.ts `currentUser`
pub fn current_user() -> Option<Rc<User>> {
    state::users().current_user()
}

// ---- keys ----

/// features/input/state/InputKeybind.ts `getByAction(action).combo`
pub fn shortcut(action: &str) -> Option<KeyCombo> {
    KeybindCommand::parse(action).map(|action| state::input_keybind().get_by_action(action).combo)
}
/// features/input/state/InputKeybind.ts `isPushToTalkEffective`
pub fn push_to_talk_effective() -> bool {
    state::input_keybind().is_push_to_talk_effective()
}
/// features/input/state/InputKeybind.ts `isPushToMuteEffective`
pub fn push_to_mute_effective() -> bool {
    state::input_keybind().is_push_to_mute_effective()
}
/// features/input/state/InputKeybind.ts `pushToMuteHeld`
pub fn push_to_mute_held() -> bool {
    state::input_keybind().push_to_mute_held()
}
/// features/input/utils/PushToTalkHint.ts `getPushToTalkHint`: how the push-to-talk key is called
pub fn push_to_talk_key() -> Option<Str> {
    None
}

// ---- controls ----

/// features/ui/hooks/usePopout.ts `isOpen`
pub fn popout_open(unique_id: &'static str) -> bool {
    ui_base::state::popouts().is_open(unique_id)
}
/// features/ui/commands/ContextMenuCommands.ts `openFromEvent`; `render` gets what closes the menu
pub fn open_context_menu(event: &MouseEvent, render: impl Fn(Callback) -> Node + 'static) {
    context_menu_commands::open_from_event(event, render, ContextMenuConfig::default());
}

pub use shared::notification_dot::NotificationDot;
pub use shared::typing::Typing;

// ---- layers ----

pub use ui_base::popover::{Popout, Popouts};
pub use shared::avatar::StatusAwareAvatar;
pub use ui::action_menu::ContextMenu;
pub use ui::toast::Toasts;
/// features/voice/components/LazyVoiceComponents.tsx `LazyPiPOverlay` and `LazyVoicePopoutHost`, once voice runs
#[component]
pub fn VoiceOverlays() -> Node {
    Node::Empty
}
/// features/ui/state/LayerManager.ts `init`
pub fn start_layer_manager() {
    ui::state::layer_manager().init();
}
/// features/ui/commands/ToastCommands.ts `createToast` with type `info`
pub fn show_info_toast(text: Str, timeout_ms: u32) {
    use ui::state::{ToastProps, ToastType};
    ui::commands::toast_commands::create_toast(ToastProps::new(ToastType::Info, text).timeout(timeout_ms as i32));
}
/// lib/overlay/OverlayContextMenu.tsx: opens `GuildMemberContextMenu` or `UserContextMenu`; `false` when nobody knows the person
pub fn open_person_context_menu(event: &web::MouseEvent, user: Id, guild: Option<Id>, channel: Option<Id>) -> bool {
    use state::slots::{MemberShown, MenuFor, GUILD_MEMBER_CONTEXT_MENU, USER_CONTEXT_MENU};
    let Some(user) = untracked(|| state::users().get_user(user)) else { return false };
    if !GUILD_MEMBER_CONTEXT_MENU.is_filled() || !USER_CONTEXT_MENU.is_filled() {
        return false;
    }
    let menu = move |on_close: Callback| match guild {
        Some(guild) => {
            GUILD_MEMBER_CONTEXT_MENU.call(MenuFor { about: MemberShown { user: user.clone(), guild, channel, member: None }, on_close })
        }
        None => USER_CONTEXT_MENU.call(MenuFor { about: user.clone(), on_close }),
    };
    let Some(target) = event.target().and_then(|target| target.dyn_into::<HtmlElement>().ok()) else { return false };
    let point = Some((f64::from(event.client_x()), f64::from(event.client_y())));
    ui::commands::context_menu_commands::open_for_element(&target, menu, point, Default::default());
    true
}
/// features/ui/state/Modal.ts `hasModalOpen`
pub fn has_modal_open() -> bool {
    ui::commands::modal_commands::has_modal_open()
}
/// features/ui/state/Popout.ts `getPopouts().length > 0`
pub fn has_popouts_open() -> bool {
    !ui_base::state::popouts().in_document(&dom::document()).is_empty()
}
/// features/ui/state/MediaViewer.ts `isOpen`
pub fn media_viewer_open() -> bool {
    state::slots::MEDIA_VIEWER_IS_OPEN.is_filled() && state::slots::MEDIA_VIEWER_IS_OPEN.call(())
}
/// features/search/state/QuickSwitcher.ts `getIsOpen`
pub fn quick_switcher_open() -> bool {
    state::slots::QUICK_SWITCHER_IS_OPEN.is_filled() && state::slots::QUICK_SWITCHER_IS_OPEN.call(())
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
pub fn push_modal(render: impl Fn() -> Node + 'static) {
    modal_commands::push(modal_commands::modal(render));
}
/// features/ui/commands/ModalCommands.ts `pushToPortalHost`
pub fn push_modal_to_portal_host(render: impl Fn() -> Node + 'static, portal_host: &HtmlElement) {
    modal_commands::push_to_portal_host(modal_commands::modal(render), portal_host.clone());
}

// ---- the bars ----

/// features/app/state/ClientReadiness.ts `isClientBooting`
pub fn client_booting() -> bool {
    state::app::client_readiness::is_client_booting()
}
/// features/app/state/ClientReadiness.ts `isClientReconnecting` (with it: `!Initialization.isReady`)
pub fn client_reconnecting() -> bool {
    state::app::client_readiness::is_client_reconnecting()
}
/// features/app/state/Initialization.ts `hasError`
pub fn start_failed() -> bool {
    state::initialization().has_error()
}
/// features/app/ConnectionRecovery.ts `retryStalledConnection`
pub fn retry_stalled_connection() {
    host::gateway::connection().start();
}

pub use state::app::runtime_config_snapshot::InstanceNotice;
/// features/app/state/RuntimeConfig.ts `instanceNotice`
pub fn instance_notice() -> Option<InstanceNotice> {
    state::runtime_config().instance_notice()
}
/// features/app/state/RuntimeConfig.ts `revalidateDiscovery`
pub fn revalidate_discovery() {
    view::spawn(async {
        let _ = state::runtime_config().revalidate_discovery().await;
    });
}
/// features/app/state/RuntimeConfig.ts `productName`
pub fn product_name() -> Str {
    state::app::active_instance_product_name::get_active_instance_product_name()
}
/// features/messaging/utils/InAppLinkUtils.tsx `openInAppOrExternalUrl`
pub fn open_in_app_or_external_url(url: &str) {
    crate::router::in_app_links::open_in_app_or_external_url(url.to_string().into(), None);
}

/// features/streamer_mode/state/StreamerMode.ts `shouldShowNagbar`
pub fn streamer_mode_shows_bar() -> bool {
    state::streamer_mode().should_show_nagbar()
}
/// features/streamer_mode/state/StreamerMode.ts `dismissNagbar`
pub fn dismiss_streamer_mode_bar() {
    state::streamer_mode().dismiss_nagbar();
}
/// features/streamer_mode/state/StreamerMode.ts `disable`
pub fn disable_streamer_mode() {
    state::streamer_mode().disable();
}

/// features/theme_settings/state/ThemeSettingsState.ts `customCssOff`
pub fn custom_css_off() -> bool {
    shared::theme_settings::applied_css().custom_css_off()
}
/// features/theme_settings/state/ThemeSettingsState.ts `setCustomCssOff`
pub fn set_custom_css_off(off: bool) {
    shared::theme_settings::applied_css().set_custom_css_off(off);
}

/// features/theme/state/WindowsFont.ts `useFluxerSans || nagbarDismissed`
pub fn windows_font_settled() -> bool {
    windows_font().use_fluxer_sans() || windows_font().nagbar_dismissed()
}
/// features/theme/state/WindowsFont.ts `dismissNagbar`
pub fn dismiss_windows_font_bar() {
    windows_font().dismiss_nagbar();
}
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

pub use state::voice::voice_session_restore::VoiceSnapshot;
/// features/voice/state/VoiceSessionRestore.ts `isHydrated`
pub fn voice_snapshot_read() -> bool {
    voice_session_restore().is_hydrated()
}
/// features/voice/state/VoiceSessionRestore.ts `getSnapshotForUser`
pub fn voice_snapshot(user: Option<Id>) -> Option<VoiceSnapshot> {
    voice_session_restore().get_snapshot_for_user(user)
}
/// features/voice/state/VoiceSessionRestore.ts `clearSnapshot`
pub fn clear_voice_snapshot() {
    voice_session_restore().clear_snapshot();
}
/// `engine.restoreVoiceSession(...)`, without turning camera and screen on again.
pub fn restore_voice_session(snapshot: &VoiceSnapshot) {
    VOICE_COMMAND.call(VoiceCommand::Connect { guild: snapshot.guild, channel: snapshot.channel });
}
/// features/voice/engine/VoiceRuntime.ts `connection.connecting`
pub fn voice_connecting() -> bool {
    let call = VOICE_CONNECTION.call(());
    call.channel.is_some() && !call.connected
}
/// features/channel/utils/ChannelUtils.ts `getDMDisplayName`
pub fn dm_display_name(channel: &state::Channel) -> Str {
    state::channel::channel_utils::get_dm_display_name(channel)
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
