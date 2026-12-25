#![cfg_attr(
    all(
        not(debug_assertions),
        target_os = "windows",
        not(feature = "audio-bench")
    ),
    windows_subsystem = "windows"
)]

// First: `log_line!` is used by every module below.
#[macro_use]
mod client_log;
mod page_watch;
mod window_choice;
mod start_problem;
mod access_check;
mod audio_wake;
mod audio_model_lab;
mod build_metadata;
#[cfg(windows)]
mod windows_audio;

#[cfg(windows)]
mod account_webview;
#[cfg(feature = "web-ui")]
mod fluxer_bridge;
#[cfg(feature = "web-ui")]
mod help_web_panel;
#[cfg(feature = "web-ui")]
mod preferences_file;
#[cfg(feature = "web-ui")]
mod web_shell;
mod adaptive_audio;
mod arrival_delay;
#[cfg(feature = "native-rtc")]
mod adaptive_video;
mod host_status;
mod lan_host;
mod lan_profile;
mod preference_writer;
mod server_creation;
mod squads;
mod passkeys;
mod appearance;
#[cfg(feature = "native-rtc")]
mod application_audio;
#[cfg(feature = "native-rtc")]
mod audio_activity;
#[cfg(windows)]
mod audio_duck;
#[cfg(feature = "native-rtc")]
mod audio_echo;
mod audio_resample;
mod audio_settings;
#[cfg(feature = "web-ui")]
mod relay_web;
mod audio_gain;
mod silero_vad;
mod self_listen;
mod server_icon_cache;
mod voice_priority;
#[cfg(feature = "native-rtc")]
mod viewer_path;
mod delay_estimate;
mod device_follow;
mod device_watch;
mod audio_setup;
mod voice_problem;
mod voice_quality;
mod call_alerts;
mod call_key_schedule;
mod capture;
#[cfg(feature = "web-ui")]
mod share_thumbnails;
mod account_dns_fallback;
mod central_account;
mod cleartext;
mod chat_features;
mod chat_media;
mod voice_clips;
mod chat_state;
mod community;
mod community_friends;
mod connection_errors;
mod connection_path;
mod connection_setup;
mod conversation_state;
mod direct_targets;
#[cfg(all(not(windows), feature = "web-ui-loopback"))]
mod dev_vault;
mod credential_vault;
mod direct_voice;
mod e2ee;
mod embedded_network;
mod emoji;
mod firewall_check;
mod game_activity;
mod i18n;
mod spellcheck;
mod streamer_mode;
mod taskbar_badge;
mod gateway_control;
mod gif_library;
#[cfg(all(windows, feature = "native-rtc"))]
mod graphics_capture;
mod handover_client;
mod handover_runtime;
mod helper_liveness;
#[cfg(all(windows, feature = "native-rtc"))]
mod hardware_encoder;
#[cfg(all(windows, feature = "native-rtc"))]
mod gpu_benchmark;
mod host_measurements;
mod host_route;
mod takeover_copy;
mod host_locator;
mod host_locator_ack;
mod host_locator_outbox;
mod host_locator_renewal;
#[cfg(windows)]
mod instance_identity;
mod guest_join;
mod invitation;
mod invitation_clipboard;
mod invitation_launch;
mod invitation_probe;
mod invitation_routes;
mod invite_proof;
mod iroh_route;
mod service_route;
mod lan_discovery;
mod lan_pairing;
mod local_host;
mod local_voice_gateway;
mod media;
mod message_format;
#[cfg(windows)]
mod native_invitation_wake;
mod network;
mod dpdfnet;
mod noise_suppressor;
mod notifications;
mod online_gifs;
#[cfg(all(windows, feature = "native-rtc"))]
mod process_audio;
mod profile_paths;
mod data_location;
mod protection;
mod recovery;
mod history_transfer;
mod replica_copy;
mod route_choice;
#[cfg(feature = "native-rtc")]
mod rtc;
mod safety_number;
mod search_filters;
mod service_health;
mod video_quality;
#[cfg(test)]
mod honest_claims;
#[cfg(windows)]
mod single_instance;
mod sound_cues;
mod sound_customization;
mod tailscale_connect;
mod timeline;
mod tls_crypto;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod startup;
mod unread_navigation;
mod update_ui;
#[cfg(windows)]
mod url_protocol;
mod voice_connection;
mod voice_jitter;
mod voice_chain;
mod voice_limiter;
mod receive_level;
mod voice_output;
mod voice_gate;
mod camera_watch;
mod click_suppression;
#[cfg(any(test, feature = "audio-bench"))]
#[cfg_attr(not(test), allow(dead_code))]
mod voice_test_signals;
#[cfg(any(test, feature = "audio-bench"))]
mod audio_bench;
mod voice_preroll;
mod voice_recovery;
mod voice_tunnel;
mod voice_ui_state;

fn main() -> eframe::Result<()> {
    // The audio bench is this binary's module tree with its own entry point.
    #[cfg(feature = "audio-bench")]
    if option_env!("CARGO_BIN_NAME") == Some("audio-bench") {
        std::process::exit(audio_bench::run_cli());
    }
    tls_crypto::initialize();
    // A Relay restarted by this process re-reads its data location itself.
    data_location::forget_inherited();
    let original_args: Vec<_> = std::env::args_os().collect();
    let args: Vec<String> = original_args
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let installation = relay_protocol::installation::inspect_startup(&args);
    if args.iter().any(|arg| arg == "--installation-status") {
        println!("{}", installation.diagnostic());
        std::process::exit(if installation.is_ready() { 0 } else { 2 });
    }
    if args.iter().any(|arg| arg == "--build-info") {
        println!("{}", build_metadata::current().json());
        return Ok(());
    }
    #[cfg(all(windows, feature = "native-rtc"))]
    if args.len() == 2 && args[1] == "--benchmark-gpu" {
        match gpu_benchmark::run() {
            Ok(report) => println!("{report}"),
            Err(error) => {
                println!("{}", serde_json::json!({"error": error}));
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    // Helper runs (the installer registering links or the start with Windows)
    // and isolated runs end with a code, not with a dialog.
    let ordinary = args.iter().skip(1).all(|arg| {
        arg == "--start-in-tray" || arg.starts_with("--wait-for-installer=")
    }) && !invitation_launch::STORAGE_OVERRIDES
        .iter()
        .any(|name| std::env::var_os(name).is_some());
    start_problem::set_silent(!ordinary);
    if let Some(folder) = client_log::folder_for(&args) {
        client_log::open(&folder);
    }
    crate::client_log::trace("log open");
    if !installation.is_ready() {
        log_line!("start", "the installation is not whole: {}", installation.diagnostic());
        #[cfg(windows)]
        if matches!(url_protocol::operation(&args), Ok(Some(_)))
            || args.iter().any(|arg| matches!(arg.as_str(), "--register-windows-startup" | "--unregister-windows-startup")) {
            eprintln!("{}", installation.diagnostic());
            std::process::exit(2);
        }
        #[cfg(feature = "web-ui")]
        web_shell::show_installation_repair_dialog(args.iter().any(|arg| arg == "--background"));
        #[cfg(not(feature = "web-ui"))]
        eprintln!("Installation needs repair. Run the Relay installer again.");
        std::process::exit(2);
    }
    if original_args.iter().any(|arg| arg.to_str().is_none()) {
        start_problem::fatal("It was started with a request it cannot read.");
    }
    let intent = match invitation_launch::parse(&args) {
        Ok(intent) => intent,
        Err(error) => {
            invitation_launch::failed(error);
        }
    };
    let storage_override = invitation_launch::STORAGE_OVERRIDES
        .iter()
        .any(|name| std::env::var_os(name).is_some());
    let personal = match invitation_launch::personal(&args, storage_override) {
        Ok(personal) => personal,
        Err(error) => {
            start_problem::fatal(&error);
        }
    };
    let initial = match intent {
        invitation_launch::Intent::Ordinary => None,
        invitation_launch::Intent::Invitation(invite) => Some(invite),
    };
    if initial.is_some() && (!personal || !cfg!(windows)) {
        invitation_launch::failed("Open Relay and paste the invitation in Join with an invitation.");
    }
    #[cfg(windows)]
    match url_protocol::operation(&args) {
        Ok(Some(operation)) => {
            if !url_protocol::installation_allowed(personal, &installation) {
                eprintln!("Invitation links are unchanged for isolated profiles.");
                std::process::exit(2);
            }
            let result = match operation {
                url_protocol::Operation::Register => url_protocol::register_current(),
                url_protocol::Operation::Unregister => url_protocol::unregister_current(),
            };
            std::process::exit(
                if matches!(
                    result,
                    url_protocol::Outcome::Ready
                        | url_protocol::Outcome::Removed
                        | url_protocol::Outcome::Preserved
                ) {
                    0
                } else {
                    2
                },
            );
        }
        Ok(None) => {}
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    }
    #[cfg(windows)]
    if let Some(invitation) = initial {
        if let Err(error) = single_instance::open(invitation) {
            invitation_launch::failed(error);
        }
        return Ok(());
    }
    let mut launch = invitation_launch::Launch::default();
    let start_in_tray = cfg!(windows) && args.iter().any(|arg| arg == "--start-in-tray");
    #[cfg(windows)]
    if args.iter().any(|arg| arg == "--register-windows-startup") {
        startup::initialize(startup::allowed(personal, &installation));
        std::process::exit(if startup::status().is_some_and(|(_, error)| error.is_none()) { 0 } else { 2 });
    }
    #[cfg(windows)]
    if args.iter().any(|arg| arg == "--unregister-windows-startup") {
        let removed = startup::allowed(personal, &installation)
            && startup::unregister_current().is_ok();
        std::process::exit(if removed { 0 } else { 2 });
    }
    #[cfg(windows)]
    let _main_owner = if personal {
        let elect = || if start_in_tray { single_instance::start_in_background() } else { single_instance::start(None) };
        let mut elected = elect();
        // The first one may just be slow to start.
        let patience = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while matches!(elected, Err(single_instance::BUSY)) && std::time::Instant::now() < patience {
            elected = elect();
        }
        // A Relay that hangs, also while it closes, used to swallow every new
        // start: nothing happened until the PC was restarted.
        if matches!(elected, Err(single_instance::BUSY)) && !start_in_tray {
            log_line!("start", "another Relay is open and does not answer");
            if start_problem::ask("Relay is already open, but it does not answer. It may still be starting.\n\nEnd it and start Relay again? A call you are in ends.") {
                log_line!("start", "the person chose to end the other Relay");
                if let Err(error) = single_instance::end_unresponsive() {
                    log_line!("start", "the other Relay could not be ended: {error}");
                }
                for _ in 0..20 {
                    elected = elect();
                    if elected.is_ok() {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(250));
                }
            } else {
                return Ok(());
            }
        }
        match elected {
            Ok(single_instance::Start::Owner(owner, inbox)) => {
                launch.inbox = Some(inbox);
                launch.register_protocol =
                    url_protocol::installation_allowed(personal, &installation);
                Some(owner)
            }
            Ok(single_instance::Start::Forwarded) => return Ok(()),
            Err(error) => start_problem::fatal(error),
        }
    } else {
        None
    };
    #[cfg(windows)]
    startup::initialize(startup::allowed(personal, &installation));
    if let Err(error) = profile_paths::configure(&args) {
        start_problem::fatal(&error);
    }
    // The normal profile may live in a folder the user chose in Settings.
    // Explicit profiles and storage overrides keep their own isolation.
    if !storage_override && matches!(profile_paths::requested_root(&args), Ok(None)) {
        match data_location::startup(personal) {
            Ok(true) => {}
            Ok(false) => std::process::exit(2),
            Err(error) => start_problem::fatal(&error),
        }
    }
    let previous = client_log::begin_run();
    crate::client_log::trace("begin_run");
    log_line!("start", "Relay {} starts{}", env!("CARGO_PKG_VERSION"), if start_in_tray { " in the notification area" } else { "" });
    relay_updater::initialize_tls_provider();
    crate::client_log::trace("tls");
    #[cfg(all(feature = "web-ui", any(windows, feature = "web-ui-loopback")))]
    {
        std::process::exit(web_shell::run(launch, previous));
    }
    #[cfg(not(all(feature = "web-ui", any(windows, feature = "web-ui-loopback"))))]
    {
        let _ = (launch, previous);
        eprintln!("The Relay app runs on Windows. Developers: relay-web --loopback");
        std::process::exit(2);
    }
}

#[allow(unused_imports)]
use eframe::egui;

mod thread_priority;
mod voice_qos;

mod device_queue;
