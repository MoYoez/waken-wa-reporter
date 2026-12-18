use tauri::{AppHandle, State};

#[cfg(desktop)]
use super::helpers::discord_start_error_code;
use super::helpers::reporter_start_error_code;
use crate::{
    backend_locale::load_locale,
    models::{AiAgentStatusPreview, ApiResult, ClientConfig, RealtimeReporterSnapshot},
    realtime_reporter::{snapshot_result, ReporterRuntime},
};
#[cfg(desktop)]
use crate::{discord_presence::DiscordPresenceRuntime, models::DiscordPresenceSnapshot};

pub fn preview_ai_agent_status(
    app: AppHandle,
    config: ClientConfig,
) -> Result<ApiResult<AiAgentStatusPreview>, String> {
    let preview = crate::ai_agent_bridge::preview_ai_agent_status(&config, load_locale(&app));
    Ok(ApiResult::success(200, preview))
}

pub fn start_realtime_reporter(
    app: AppHandle,
    reporter: State<'_, ReporterRuntime>,
    config: ClientConfig,
) -> Result<ApiResult<RealtimeReporterSnapshot>, String> {
    match reporter.start(config, load_locale(&app)) {
        Ok(snapshot) => Ok(ApiResult::success(200, snapshot)),
        Err(error) => Ok(ApiResult::failure_localized(
            400,
            reporter_start_error_code(&error).map(str::to_string),
            error,
            None,
            None,
        )),
    }
}

pub fn stop_realtime_reporter(
    reporter: State<'_, ReporterRuntime>,
) -> Result<ApiResult<RealtimeReporterSnapshot>, String> {
    Ok(ApiResult::success(200, reporter.stop()))
}

pub fn get_realtime_reporter_snapshot(
    reporter: State<'_, ReporterRuntime>,
) -> Result<ApiResult<RealtimeReporterSnapshot>, String> {
    Ok(snapshot_result(&reporter))
}

#[cfg(desktop)]
pub fn set_autostart_enabled(app: AppHandle, enabled: bool) -> Result<ApiResult<bool>, String> {
    use crate::autostart;

    let outcome = if enabled {
        autostart::enable(&app, &[crate::AUTOSTART_ARG])
    } else {
        autostart::disable(&app)
    };

    if let Err(error) = outcome {
        let code = if enabled {
            "backendErrors.autostartEnableFailed"
        } else {
            "backendErrors.autostartDisableFailed"
        };
        return Ok(ApiResult::failure_localized(
            500,
            Some(code.to_string()),
            error,
            None,
            None,
        ));
    }

    match autostart::is_enabled(&app) {
        Ok(state) => Ok(ApiResult::success(200, state)),
        Err(error) => Ok(ApiResult::failure_localized(
            500,
            Some("backendErrors.autostartQueryFailed".to_string()),
            error,
            None,
            None,
        )),
    }
}

#[cfg(desktop)]
pub fn is_autostart_enabled(app: AppHandle) -> Result<ApiResult<bool>, String> {
    match crate::autostart::is_enabled(&app) {
        Ok(state) => Ok(ApiResult::success(200, state)),
        Err(error) => Ok(ApiResult::failure_localized(
            500,
            Some("backendErrors.autostartQueryFailed".to_string()),
            error,
            None,
            None,
        )),
    }
}

#[cfg(desktop)]
pub fn start_discord_presence_sync(
    app: AppHandle,
    discord_presence_runtime: State<'_, DiscordPresenceRuntime>,
    config: ClientConfig,
) -> Result<ApiResult<DiscordPresenceSnapshot>, String> {
    match discord_presence_runtime.start(config, load_locale(&app)) {
        Ok(snapshot) => Ok(ApiResult::success(200, snapshot)),
        Err(error) => Ok(ApiResult::failure_localized(
            400,
            discord_start_error_code(&error).map(str::to_string),
            error,
            None,
            None,
        )),
    }
}

#[cfg(desktop)]
pub fn stop_discord_presence_sync(
    discord_presence_runtime: State<'_, DiscordPresenceRuntime>,
) -> Result<ApiResult<DiscordPresenceSnapshot>, String> {
    Ok(ApiResult::success(200, discord_presence_runtime.stop()))
}

#[cfg(desktop)]
pub fn get_discord_presence_snapshot(
    discord_presence_runtime: State<'_, DiscordPresenceRuntime>,
) -> Result<ApiResult<DiscordPresenceSnapshot>, String> {
    Ok(ApiResult::success(200, discord_presence_runtime.snapshot()))
}
