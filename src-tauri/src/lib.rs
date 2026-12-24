#[cfg(target_os = "android")]
mod android_reporter;
#[cfg(desktop)]
mod autostart;
mod backend_locale;
mod commands;
mod http_client;
mod import_config;
mod models;
mod platform;
#[cfg(not(target_os = "ios"))]
mod plugin_bridge;
#[cfg(not(target_os = "ios"))]
mod plugins;
mod realtime_reporter;
mod reporter_config;
mod runtime_utils;
mod state_store;
mod token_cipher;
#[cfg(desktop)]
mod tray;
#[cfg(desktop)]
mod updater;

#[cfg(desktop)]
use serde::Serialize;
#[cfg(desktop)]
use tauri::Manager;
#[cfg(all(desktop, target_os = "macos"))]
use tauri::RunEvent;
#[cfg(desktop)]
use tauri::{Emitter, WindowEvent};
#[cfg(desktop)]
use tauri_plugin_autostart::MacosLauncher;

#[cfg(desktop)]
#[cfg(desktop)]
use realtime_reporter::config_is_ready;
#[cfg(not(target_os = "android"))]
use realtime_reporter::ReporterRuntime;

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

    // Registered before the WebView exists: registering in `setup` holds the plugin
    // lock while waiting for the main thread, which may need that lock to load the page.
    #[cfg(target_os = "android")]
    let builder = builder
        .plugin(tauri_plugin_barcode_scanner::init())
        .plugin(tauri_plugin_notification::init());

    #[cfg(not(target_os = "android"))]
    let builder = builder.manage(ReporterRuntime::new());

    let builder = builder
        .setup(|app| {
            #[cfg(not(target_os = "ios"))]
            plugins::init_for_app(app.handle())?;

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

                if started_from_autostart {
                    let _ = tray::hide_main_window(app.handle());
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
                } else if let WindowEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) =
                    event
                {
                    plugins::register_dropped_paths(paths);
                }
            }
        });

    #[cfg(not(target_os = "ios"))]
    let builder = builder.register_uri_scheme_protocol("waken-plugin", |_context, request| {
        plugins::serve_ui(request)
    });

    #[cfg(desktop)]
    let builder = builder.invoke_handler(tauri::generate_handler![
        commands::load_app_state,
        commands::save_app_state,
        commands::restart_app,
        commands::set_autostart_enabled,
        commands::is_autostart_enabled,
        commands::open_devtools,
        commands::close_devtools,
        commands::toggle_devtools,
        commands::check_app_update,
        commands::install_app_update,
        commands::list_plugins,
        commands::install_plugin,
        commands::inspect_plugin,
        commands::download_plugin,
        commands::read_dropped_plugin_file,
        commands::uninstall_plugin,
        commands::set_plugin_enabled,
        commands::open_plugins_dir,
        commands::set_plugin_settings,
        commands::plugin_bridge_call,
        commands::parse_imported_integration_config,
        commands::get_client_capabilities,
        commands::submit_activity_report,
        commands::get_public_activity_feed,
        commands::list_inspiration_entries,
        commands::probe_connectivity,
        commands::start_reporter_authorization,
        commands::exchange_reporter_authorization,
        commands::create_inspiration_entry,
        commands::upload_inspiration_asset,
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
        commands::start_reporter_authorization,
        commands::exchange_reporter_authorization,
        commands::create_inspiration_entry,
        commands::upload_inspiration_asset,
        commands::start_realtime_reporter,
        commands::stop_realtime_reporter,
        commands::get_realtime_reporter_snapshot,
        commands::run_platform_self_test,
        commands::request_accessibility_permission,
        commands::get_android_permission_status,
        commands::request_android_usage_access,
        commands::request_android_notification_access,
        commands::open_android_battery_settings,
        #[cfg(not(target_os = "ios"))]
        commands::list_plugins,
        #[cfg(not(target_os = "ios"))]
        commands::install_plugin,
        #[cfg(not(target_os = "ios"))]
        commands::inspect_plugin,
        #[cfg(not(target_os = "ios"))]
        commands::download_plugin,
        #[cfg(not(target_os = "ios"))]
        commands::uninstall_plugin,
        #[cfg(not(target_os = "ios"))]
        commands::set_plugin_enabled,
        #[cfg(not(target_os = "ios"))]
        commands::set_plugin_settings,
        #[cfg(not(target_os = "ios"))]
        commands::plugin_bridge_call,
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
