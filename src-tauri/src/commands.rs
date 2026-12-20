mod app_state;
mod helpers;
mod http;
mod platform;
mod runtime;

use serde_json::Value;
use tauri::AppHandle;
use tauri::State;

#[cfg(desktop)]
use crate::discord_presence::DiscordPresenceRuntime;
#[cfg(desktop)]
use crate::models::DiscordPresenceSnapshot;
use crate::models::{
    ActivityPayload, AiAgentStatusPreview, AndroidPermissionStatus, ApiResult, AppStatePayload,
    ClientCapabilities, ClientConfig, ExistingReporterConfig, ImportedIntegrationConfig,
    InspirationEntryCreateInput, PlatformSelfTestResult, RealtimeReporterSnapshot,
};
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

#[cfg(desktop)]
#[tauri::command]
pub async fn get_service_status(app: AppHandle) -> Result<ApiResult<String>, String> {
    tauri::async_runtime::spawn_blocking(move || crate::mint_service::get_status(app))
        .await
        .map_err(|error| error.to_string())
}

/// Blocks on the UAC prompt on Windows, so it runs off the main thread.
#[cfg(desktop)]
#[tauri::command]
pub async fn set_service_installed(
    app: AppHandle,
    installed: bool,
) -> Result<ApiResult<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::mint_service::set_service_installed(app, installed)
    })
    .await
    .map_err(|error| error.to_string())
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
pub async fn create_inspiration_entry(
    config: ClientConfig,
    input: InspirationEntryCreateInput,
) -> Result<ApiResult<Value>, String> {
    http::create_inspiration_entry(config, input).await
}

#[tauri::command]
pub async fn upload_inspiration_asset(
    config: ClientConfig,
    image_data_url: String,
) -> Result<ApiResult<Value>, String> {
    http::upload_inspiration_asset(config, image_data_url).await
}

#[tauri::command]
pub fn preview_ai_agent_status(
    app: AppHandle,
    config: ClientConfig,
) -> Result<ApiResult<AiAgentStatusPreview>, String> {
    runtime::preview_ai_agent_status(app, config)
}

#[tauri::command]
pub fn start_realtime_reporter(
    app: AppHandle,
    reporter: State<'_, ReporterRuntime>,
    config: ClientConfig,
) -> Result<ApiResult<RealtimeReporterSnapshot>, String> {
    runtime::start_realtime_reporter(app, reporter, config)
}

#[tauri::command]
pub fn stop_realtime_reporter(
    reporter: State<'_, ReporterRuntime>,
) -> Result<ApiResult<RealtimeReporterSnapshot>, String> {
    runtime::stop_realtime_reporter(reporter)
}

#[tauri::command]
pub fn get_realtime_reporter_snapshot(
    reporter: State<'_, ReporterRuntime>,
) -> Result<ApiResult<RealtimeReporterSnapshot>, String> {
    runtime::get_realtime_reporter_snapshot(reporter)
}

#[cfg(desktop)]
#[tauri::command]
pub fn start_discord_presence_sync(
    app: AppHandle,
    discord_presence_runtime: State<'_, DiscordPresenceRuntime>,
    config: ClientConfig,
) -> Result<ApiResult<DiscordPresenceSnapshot>, String> {
    runtime::start_discord_presence_sync(app, discord_presence_runtime, config)
}

#[cfg(desktop)]
#[tauri::command]
pub fn stop_discord_presence_sync(
    discord_presence_runtime: State<'_, DiscordPresenceRuntime>,
) -> Result<ApiResult<DiscordPresenceSnapshot>, String> {
    runtime::stop_discord_presence_sync(discord_presence_runtime)
}

#[cfg(desktop)]
#[tauri::command]
pub fn get_discord_presence_snapshot(
    discord_presence_runtime: State<'_, DiscordPresenceRuntime>,
) -> Result<ApiResult<DiscordPresenceSnapshot>, String> {
    runtime::get_discord_presence_snapshot(discord_presence_runtime)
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
