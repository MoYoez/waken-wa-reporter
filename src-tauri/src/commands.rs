mod app_state;
mod helpers;
mod http;
mod platform;
mod runtime;

use serde_json::Value;
use tauri::AppHandle;
#[cfg(not(target_os = "android"))]
use tauri::State;

use crate::models::{
    ActivityPayload, AndroidPermissionStatus, ApiResult, AppStatePayload, ClientCapabilities,
    ClientConfig, ExistingReporterConfig, ImportedIntegrationConfig, InspirationEntryCreateInput,
    PlatformSelfTestResult, RealtimeReporterSnapshot,
};
#[cfg(not(target_os = "android"))]
use crate::realtime_reporter::ReporterRuntime;

#[tauri::command]
pub fn load_app_state(app: AppHandle) -> Result<AppStatePayload, String> {
    app_state::load_app_state(app)
}

#[tauri::command]
pub fn save_app_state(
    app: AppHandle,
    payload: Value,
) -> Result<ApiResult<AppStatePayload>, String> {
    app_state::save_app_state(app, payload)
}

#[tauri::command]
pub fn restart_app(app: AppHandle) -> Result<(), String> {
    app_state::restart_app(app)
}

#[cfg(desktop)]
#[tauri::command]
pub fn set_autostart_enabled(app: AppHandle, enabled: bool) -> Result<ApiResult<bool>, String> {
    runtime::set_autostart_enabled(app, enabled)
}

#[cfg(desktop)]
#[tauri::command]
pub fn is_autostart_enabled(app: AppHandle) -> Result<ApiResult<bool>, String> {
    runtime::is_autostart_enabled(app)
}

#[cfg(not(target_os = "ios"))]
type PluginListResult = Result<ApiResult<Vec<crate::plugins::PluginInfo>>, String>;

/// Runs a plugin action off the main thread and returns the refreshed list.
#[cfg(not(target_os = "ios"))]
async fn plugin_action(
    action: impl FnOnce() -> Result<(), String> + Send + 'static,
) -> PluginListResult {
    let result = tauri::async_runtime::spawn_blocking(action)
        .await
        .map_err(|error| error.to_string())?;
    Ok(plugin_api(result.map(|()| crate::plugins::list())))
}

#[cfg(not(target_os = "ios"))]
fn plugin_api<T>(result: Result<T, String>) -> ApiResult<T> {
    match result {
        Ok(value) => ApiResult::success(200, value),
        Err(error) => ApiResult::failure_localized(
            500,
            Some("backendErrors.pluginFailed".to_string()),
            error,
            None,
            None,
        ),
    }
}

/// Runs a user action through the plugin action hooks: `before_action` may
/// rewrite or cancel it, `action_middle` may handle it instead of `handler`,
/// and `after_action` sees the outcome.
#[cfg(not(target_os = "ios"))]
async fn with_action_hooks<T, F, Fut>(
    action: crate::plugins::Action,
    payload: T,
    handler: F,
) -> Result<ApiResult<Value>, String>
where
    T: serde::Serialize + serde::de::DeserializeOwned,
    F: FnOnce(T) -> Fut,
    Fut: std::future::Future<Output = Result<ApiResult<Value>, String>>,
{
    use crate::plugins::{self, Before};

    let payload = match plugins::before_action(action, payload) {
        Ok(Before::Proceed(payload)) => payload,
        Ok(Before::Cancel(reason)) => return Ok(plugin_api(Err(reason))),
        Err(error) => return Ok(plugin_api(Err(error))),
    };
    let sent = serde_json::to_value(&payload).expect("action payload serializes to JSON");
    let result = match plugins::action_middle(action, &sent) {
        Ok(Some(result)) => ApiResult::success(200, result),
        Ok(None) => handler(payload).await?,
        Err(error) => return Ok(plugin_api(Err(error))),
    };
    let outcome = if result.success {
        Ok(result.data.clone().unwrap_or(Value::Null))
    } else {
        Err(result
            .error
            .as_ref()
            .map(|error| error.message.clone())
            .unwrap_or_default())
    };
    plugins::after_action(action, &sent, outcome.as_ref().map_err(String::as_str));
    Ok(result)
}

#[cfg(desktop)]
#[tauri::command]
pub fn open_devtools(app: AppHandle) -> Result<ApiResult<bool>, String> {
    use tauri::Manager;
    let Some(window) = app.get_webview_window("main") else {
        return Ok(ApiResult::failure_localized::<String>(
            404,
            None,
            "main window not found",
            None,
            None,
        ));
    };
    window.open_devtools();
    Ok(ApiResult::success(200, true))
}

#[cfg(desktop)]
#[tauri::command]
pub fn close_devtools(app: AppHandle) -> Result<ApiResult<bool>, String> {
    use tauri::Manager;
    let Some(window) = app.get_webview_window("main") else {
        return Ok(ApiResult::failure_localized::<String>(
            404,
            None,
            "main window not found",
            None,
            None,
        ));
    };
    window.close_devtools();
    Ok(ApiResult::success(200, false))
}

#[cfg(desktop)]
#[tauri::command]
pub fn toggle_devtools(app: AppHandle) -> Result<ApiResult<bool>, String> {
    use tauri::Manager;
    let Some(window) = app.get_webview_window("main") else {
        return Ok(ApiResult::failure_localized::<String>(
            404,
            None,
            "main window not found",
            None,
            None,
        ));
    };
    if window.is_devtools_open() {
        window.close_devtools();
        Ok(ApiResult::success(200, false))
    } else {
        window.open_devtools();
        Ok(ApiResult::success(200, true))
    }
}

#[cfg(desktop)]
fn updater_api<T>(result: Result<T, String>) -> ApiResult<T> {
    match result {
        Ok(value) => ApiResult::success(200, value),
        Err(error) => ApiResult::failure_localized::<String>(500, None, error, None, None),
    }
}

#[cfg(desktop)]
#[tauri::command]
pub async fn check_app_update(
    app: AppHandle,
    channel: crate::models::UpdateChannel,
) -> Result<ApiResult<crate::updater::AvailableUpdateInfo>, String> {
    Ok(updater_api(crate::updater::check(&app, channel).await))
}

#[cfg(desktop)]
#[tauri::command]
pub async fn install_app_update(
    app: AppHandle,
    channel: crate::models::UpdateChannel,
) -> Result<ApiResult<Option<String>>, String> {
    Ok(updater_api(crate::updater::install(&app, channel).await))
}

#[cfg(not(target_os = "ios"))]
#[tauri::command]
pub fn list_plugins() -> PluginListResult {
    Ok(ApiResult::success(200, crate::plugins::list()))
}

#[cfg(not(target_os = "ios"))]
#[tauri::command]
pub async fn install_plugin(file_name: String, bytes: Vec<u8>) -> PluginListResult {
    plugin_action(move || crate::plugins::install(&file_name, &bytes)).await
}

#[cfg(not(target_os = "ios"))]
#[tauri::command]
pub async fn set_plugin_settings(
    id: String,
    values: serde_json::Map<String, Value>,
) -> PluginListResult {
    plugin_action(move || crate::plugins::set_settings(&id, &values)).await
}

/// IPC Bridge: a request from a plugin's UI script to its `on_message`.
#[cfg(not(target_os = "ios"))]
#[tauri::command]
pub async fn plugin_bridge_call(id: String, message: Value) -> Result<ApiResult<Value>, String> {
    let result =
        tauri::async_runtime::spawn_blocking(move || crate::plugins::bridge_call(&id, &message))
            .await
            .map_err(|error| error.to_string())?;
    Ok(plugin_api(result))
}

/// Reads a package's manifest and permissions without installing it.
#[cfg(not(target_os = "ios"))]
#[tauri::command]
pub async fn inspect_plugin(
    file_name: String,
    bytes: Vec<u8>,
) -> Result<ApiResult<crate::plugins::PluginInfo>, String> {
    let result =
        tauri::async_runtime::spawn_blocking(move || crate::plugins::inspect(&file_name, &bytes))
            .await
            .map_err(|error| error.to_string())?;
    Ok(plugin_api(result))
}

/// Downloads a package so the UI can inspect and then install the same bytes.
#[cfg(not(target_os = "ios"))]
#[tauri::command]
pub async fn download_plugin(url: String) -> Result<ApiResult<Vec<u8>>, String> {
    let result = tauri::async_runtime::spawn_blocking(move || crate::plugins::download(&url))
        .await
        .map_err(|error| error.to_string())?;
    Ok(plugin_api(result))
}

#[cfg(desktop)]
#[tauri::command]
pub async fn read_dropped_plugin_file(
    path: String,
) -> Result<ApiResult<crate::plugins::DroppedPluginFile>, String> {
    let result =
        tauri::async_runtime::spawn_blocking(move || crate::plugins::read_dropped_file(&path))
            .await
            .map_err(|error| error.to_string())?;
    Ok(plugin_api(result))
}

#[cfg(not(target_os = "ios"))]
#[tauri::command]
pub async fn uninstall_plugin(id: String) -> PluginListResult {
    plugin_action(move || crate::plugins::uninstall(&id)).await
}

#[cfg(not(target_os = "ios"))]
#[tauri::command]
pub async fn set_plugin_enabled(id: String, enabled: bool) -> PluginListResult {
    plugin_action(move || crate::plugins::set_enabled(&id, enabled)).await
}

#[cfg(desktop)]
#[tauri::command]
pub async fn open_plugins_dir() -> PluginListResult {
    plugin_action(crate::plugins::open_dir).await
}

#[tauri::command]
pub fn parse_imported_integration_config(
    input: String,
) -> Result<ApiResult<ImportedIntegrationConfig>, String> {
    app_state::parse_imported_integration_config(input)
}

#[tauri::command]
pub fn get_client_capabilities() -> Result<ApiResult<ClientCapabilities>, String> {
    app_state::get_client_capabilities()
}

#[tauri::command]
pub async fn submit_activity_report(
    config: ClientConfig,
    payload: ActivityPayload,
) -> Result<ApiResult<Value>, String> {
    #[cfg(not(target_os = "ios"))]
    if config.plugins_enabled {
        return with_action_hooks(
            crate::plugins::Action::SubmitActivity,
            payload,
            move |payload| http::submit_activity_report(config, payload),
        )
        .await;
    }
    http::submit_activity_report(config, payload).await
}

#[tauri::command]
pub async fn get_public_activity_feed(config: ClientConfig) -> Result<ApiResult<Value>, String> {
    http::get_public_activity_feed(config).await
}

#[tauri::command]
pub async fn list_inspiration_entries(
    config: ClientConfig,
    limit: Option<u32>,
    offset: Option<u32>,
) -> Result<ApiResult<Value>, String> {
    http::list_inspiration_entries(config, limit, offset).await
}

#[tauri::command]
pub async fn probe_connectivity(config: ClientConfig) -> Result<ApiResult<Value>, String> {
    http::probe_connectivity(config).await
}

#[tauri::command]
pub async fn start_reporter_authorization(
    config: ClientConfig,
    device_type: String,
    client_name: String,
) -> Result<ApiResult<Value>, String> {
    http::start_reporter_authorization(config, device_type, client_name).await
}

#[tauri::command]
pub async fn exchange_reporter_authorization(
    config: ClientConfig,
    request_code: String,
) -> Result<ApiResult<Value>, String> {
    http::exchange_reporter_authorization(config, request_code).await
}

#[tauri::command]
pub async fn create_inspiration_entry(
    config: ClientConfig,
    input: InspirationEntryCreateInput,
) -> Result<ApiResult<Value>, String> {
    #[cfg(not(target_os = "ios"))]
    if config.plugins_enabled {
        return with_action_hooks(
            crate::plugins::Action::PublishInspiration,
            input,
            move |input| http::create_inspiration_entry(config, input),
        )
        .await;
    }
    http::create_inspiration_entry(config, input).await
}

#[tauri::command]
pub async fn upload_inspiration_asset(
    config: ClientConfig,
    image_data_url: String,
) -> Result<ApiResult<Value>, String> {
    http::upload_inspiration_asset(config, image_data_url).await
}

#[cfg(target_os = "android")]
#[tauri::command]
pub async fn start_realtime_reporter(
    app: AppHandle,
    config: ClientConfig,
) -> Result<ApiResult<RealtimeReporterSnapshot>, String> {
    let saved = crate::state_store::load_app_state(&app)?.config;
    // The service reads the private state file. Never send a token through an Intent.
    if (config.base_url, config.api_token, config.generated_hash_key)
        != (saved.base_url, saved.api_token, saved.generated_hash_key)
    {
        return Ok(ApiResult::failure_localized(
            400,
            None::<String>,
            "请先保存当前连接设置。",
            None,
            None,
        ));
    }
    crate::android_reporter::request(app, "start").await
}

#[cfg(target_os = "android")]
#[tauri::command]
pub async fn stop_realtime_reporter(
    app: AppHandle,
) -> Result<ApiResult<RealtimeReporterSnapshot>, String> {
    crate::android_reporter::request(app, "pause").await
}

#[cfg(target_os = "android")]
#[tauri::command]
pub async fn get_realtime_reporter_snapshot(
    app: AppHandle,
    restore: Option<String>,
) -> Result<ApiResult<RealtimeReporterSnapshot>, String> {
    let command = match restore.as_deref() {
        Some(action @ ("launch" | "resume")) => {
            let saved = crate::state_store::load_app_state(&app)?.config;
            if !crate::realtime_reporter::config_is_ready(&saved) {
                "snapshot"
            } else if action == "launch" && saved.reporter_enabled {
                "launch"
            } else {
                "resume"
            }
        }
        _ => "snapshot",
    };
    crate::android_reporter::request(app, command).await
}

#[cfg(not(target_os = "android"))]
#[tauri::command]
pub fn start_realtime_reporter(
    app: AppHandle,
    reporter: State<'_, ReporterRuntime>,
    config: ClientConfig,
) -> Result<ApiResult<RealtimeReporterSnapshot>, String> {
    runtime::start_realtime_reporter(app, reporter, config)
}

#[cfg(not(target_os = "android"))]
#[tauri::command]
pub fn stop_realtime_reporter(
    reporter: State<'_, ReporterRuntime>,
) -> Result<ApiResult<RealtimeReporterSnapshot>, String> {
    runtime::stop_realtime_reporter(reporter)
}

#[cfg(not(target_os = "android"))]
#[tauri::command]
pub fn get_realtime_reporter_snapshot(
    reporter: State<'_, ReporterRuntime>,
) -> Result<ApiResult<RealtimeReporterSnapshot>, String> {
    runtime::get_realtime_reporter_snapshot(reporter)
}

#[tauri::command]
pub async fn run_platform_self_test() -> Result<ApiResult<PlatformSelfTestResult>, String> {
    platform::run_platform_self_test().await
}

#[tauri::command]
pub fn request_accessibility_permission() -> Result<ApiResult<bool>, String> {
    platform::request_accessibility_permission()
}

#[tauri::command]
pub fn get_android_permission_status() -> Result<ApiResult<AndroidPermissionStatus>, String> {
    platform::get_android_permission_status()
}

#[tauri::command]
pub fn request_android_usage_access() -> Result<ApiResult<bool>, String> {
    platform::request_android_usage_access()
}

#[tauri::command]
pub fn request_android_notification_access() -> Result<ApiResult<bool>, String> {
    platform::request_android_notification_access()
}

#[cfg(mobile)]
#[tauri::command]
pub fn open_android_battery_settings() -> ApiResult<bool> {
    match crate::platform::open_android_battery_settings() {
        Ok(()) => ApiResult::success(200, true),
        Err(error) => ApiResult::failure_localized(400, None::<String>, error, None, None),
    }
}

#[tauri::command]
pub fn open_android_reporter_notification_settings() -> Result<ApiResult<bool>, String> {
    platform::open_android_reporter_notification_settings()
}

#[tauri::command]
pub fn discover_existing_reporter_config(
    app: AppHandle,
) -> Result<ApiResult<ExistingReporterConfig>, String> {
    app_state::discover_existing_reporter_config(app)
}
