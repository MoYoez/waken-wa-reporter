mod ai_agent_bridge;
#[cfg(desktop)]
mod autostart;
mod backend_locale;
mod commands;
mod discord_presence;
mod http_client;
mod import_config;
#[cfg(desktop)]
mod mint_service;
mod models;
mod platform;
#[cfg(desktop)]
mod plugins;
mod realtime_reporter;
mod reporter_config;
mod runtime_utils;
mod state_store;
mod token_cipher;
#[cfg(desktop)]
mod tray;

#[cfg(desktop)]
use serde::Serialize;
#[cfg(any(desktop, target_os = "android"))]
use tauri::Manager;
#[cfg(all(desktop, target_os = "macos"))]
use tauri::RunEvent;
#[cfg(desktop)]
use tauri::{Emitter, WindowEvent};
#[cfg(desktop)]
use tauri_plugin_autostart::MacosLauncher;

#[cfg(desktop)]
use discord_presence::{config_is_ready as discord_config_is_ready, DiscordPresenceRuntime};
use realtime_reporter::{config_is_ready, ReporterRuntime};

#[cfg(desktop)]
const SINGLE_INSTANCE_EVENT: &str = "single-instance-attempted";
#[cfg(desktop)]
pub(crate) const AUTOSTART_ARG: &str = "--from-autostart";
#[cfg(desktop)]
const DEEP_LINK_SCHEME_PREFIX: &str = "waken-wa-reporter://";

#[cfg(desktop)]
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SingleInstancePayload {
    args: Vec<String>,
    cwd: String,
}

#[cfg(desktop)]
fn has_autostart_arg(args: &[String]) -> bool {
    args.iter().any(|arg| arg == AUTOSTART_ARG)
}

#[cfg(desktop)]
fn has_deep_link_arg(args: &[String]) -> bool {
    args.iter()
        .any(|arg| arg.starts_with(DEEP_LINK_SCHEME_PREFIX))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();

    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_deep_link::init());

    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_updater::Builder::new().build());

    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
        if has_autostart_arg(&args) {
            let _ = tray::hide_main_window(app);
            return;
        }

        let _ = tray::show_main_window(app);
        if has_deep_link_arg(&args) {
            return;
        }

        let _ = app.emit(SINGLE_INSTANCE_EVENT, SingleInstancePayload { args, cwd });
    }));

    let builder = builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_waken_android_activity::init())
        .plugin(tauri_plugin_device_info::init());

    let builder = builder.manage(ReporterRuntime::new());

    #[cfg(desktop)]
    let builder = builder.manage(DiscordPresenceRuntime::new());

    let builder = builder
        .setup(|app| {
            #[cfg(desktop)]
            plugins::init(app.handle())?;
            #[cfg(target_os = "android")]
            {
                app.handle()
                    .plugin(tauri_plugin_barcode_scanner::init())
                    .map_err(|error| -> Box<dyn std::error::Error> { error.into() })?;
                app.handle()
                    .plugin(tauri_plugin_notification::init())
                    .map_err(|error| -> Box<dyn std::error::Error> { error.into() })?;
            }

            #[cfg(desktop)]
            {
                #[cfg(target_os = "macos")]
                {
                    for resource_path in ["resources/mediaremote-adapter", "mediaremote-adapter"] {
                        if let Ok(resource_root) = app
                            .path()
                            .resolve(resource_path, tauri::path::BaseDirectory::Resource)
                        {
                            if resource_root.exists() {
                                platform::set_macos_mediaremote_adapter_root(resource_root);
                                break;
                            }
                        }
                    }
                }

                let started_from_autostart =
                    has_autostart_arg(&std::env::args().collect::<Vec<_>>());

                app.handle()
                    .plugin(tauri_plugin_autostart::init(
                        MacosLauncher::LaunchAgent,
                        Some(vec![AUTOSTART_ARG]),
                    ))
                    .map_err(|error| -> Box<dyn std::error::Error> { error.into() })?;

                tray::setup_tray(app.handle())
                    .map_err(|error| -> Box<dyn std::error::Error> { error.into() })?;

                let saved_state = state_store::load_app_state(app.handle())
                    .map_err(|error| -> Box<dyn std::error::Error> { error.into() })?;

                if saved_state.config.launch_on_startup {
                    if let Err(error) = autostart::ensure_protected(app.handle(), &[AUTOSTART_ARG])
                    {
                        eprintln!("恢复开机自启动失败：{error}");
                    }
                }

                if saved_state.config.reporter_enabled && config_is_ready(&saved_state.config) {
                    let reporter = app.state::<ReporterRuntime>();
                    let _ = reporter.start(
                        saved_state.config.clone(),
                        backend_locale::BackendLocale::from_preference(&saved_state.locale),
                    );
                }

                if saved_state.config.discord_enabled
                    && discord_config_is_ready(&saved_state.config)
                {
                    let discord_presence_runtime = app.state::<DiscordPresenceRuntime>();
                    let _ = discord_presence_runtime.start(
                        saved_state.config.clone(),
                        backend_locale::BackendLocale::from_preference(&saved_state.locale),
                    );
                }

                if started_from_autostart {
                    let _ = tray::hide_main_window(app.handle());
                }
            }

            #[cfg(target_os = "android")]
            {
                let saved_state = state_store::load_app_state(app.handle())
                    .map_err(|error| -> Box<dyn std::error::Error> { error.into() })?;

                if saved_state.config.reporter_enabled && config_is_ready(&saved_state.config) {
                    let reporter = app.state::<ReporterRuntime>();
                    let _ = reporter.start(
                        saved_state.config.clone(),
                        backend_locale::BackendLocale::from_preference(&saved_state.locale),
                    );
                }
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            #[cfg(desktop)]
            {
                if window.label() != "main" {
                    return;
                }

                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = tray::hide_main_window(window.app_handle());
                }
            }
        });

    #[cfg(desktop)]
    let builder = builder.invoke_handler(tauri::generate_handler![
        commands::load_app_state,
        commands::save_app_state,
        commands::restart_app,
        commands::set_autostart_enabled,
        commands::is_autostart_enabled,
        commands::get_service_status,
        commands::set_service_installed,
        commands::list_plugins,
        commands::install_plugin,
        commands::inspect_plugin,
        commands::download_plugin,
        commands::uninstall_plugin,
        commands::set_plugin_enabled,
        commands::open_plugins_dir,
        commands::parse_imported_integration_config,
        commands::get_client_capabilities,
        commands::submit_activity_report,
        commands::get_public_activity_feed,
        commands::list_inspiration_entries,
        commands::probe_connectivity,
        commands::create_inspiration_entry,
        commands::upload_inspiration_asset,
        commands::preview_ai_agent_status,
        commands::start_realtime_reporter,
        commands::stop_realtime_reporter,
        commands::get_realtime_reporter_snapshot,
        commands::start_discord_presence_sync,
        commands::stop_discord_presence_sync,
        commands::get_discord_presence_snapshot,
        commands::run_platform_self_test,
        commands::request_accessibility_permission,
        commands::get_android_permission_status,
        commands::request_android_usage_access,
        commands::request_android_notification_access,
        commands::open_android_reporter_notification_settings,
        commands::discover_existing_reporter_config
    ]);

    #[cfg(mobile)]
    let builder = builder.invoke_handler(tauri::generate_handler![
        commands::load_app_state,
        commands::save_app_state,
        commands::restart_app,
        commands::parse_imported_integration_config,
        commands::get_client_capabilities,
        commands::submit_activity_report,
        commands::get_public_activity_feed,
        commands::list_inspiration_entries,
        commands::probe_connectivity,
        commands::create_inspiration_entry,
        commands::upload_inspiration_asset,
        commands::preview_ai_agent_status,
        commands::start_realtime_reporter,
        commands::stop_realtime_reporter,
        commands::get_realtime_reporter_snapshot,
        commands::run_platform_self_test,
        commands::request_accessibility_permission,
        commands::get_android_permission_status,
        commands::request_android_usage_access,
        commands::request_android_notification_access,
        commands::open_android_reporter_notification_settings,
        commands::discover_existing_reporter_config
    ]);

    let app = builder
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|_app_handle, _event| {
        #[cfg(all(desktop, target_os = "macos"))]
        if let RunEvent::Reopen { .. } = _event {
            let _ = tray::show_main_window(_app_handle);
        }
    });
}
