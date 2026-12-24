//! The activity proxies commands. Only the private :reporter process calls the
//! JNI exports below, including on a sticky restart without a Tauri activity.
use std::{
    fs,
    path::Path,
    sync::{Arc, LazyLock},
};

use jni::{
    objects::{JClass, JObject, JString},
    sys::{jboolean, jstring, JNI_FALSE},
    JNIEnv,
};
use tauri::{AppHandle, Manager};
use tauri_plugin_waken_android_activity::ReporterBridge;

use crate::{
    backend_locale::BackendLocale,
    models::{ApiResult, AppStatePayload, RealtimeReporterSnapshot},
    platform::android::install_service_collector,
    plugins,
    realtime_reporter::ReporterRuntime,
    state_store::APP_STATE_FILE_NAME,
};

static REPORTER: LazyLock<ReporterRuntime> = LazyLock::new(ReporterRuntime::new);

pub async fn request(
    app: AppHandle,
    operation: &str,
) -> Result<ApiResult<RealtimeReporterSnapshot>, String> {
    let bridge = app.state::<ReporterBridge<tauri::Wry>>();
    let response = bridge
        .0
        .run_mobile_plugin_async::<String>(
            "reporter",
            serde_json::json!({ "operation": operation }),
        )
        .await;
    match response {
        Ok(json) => serde_json::from_str(&json)
            .map(|snapshot| ApiResult::success(200, snapshot))
            .map_err(|e| format!("Invalid reporter response: {e}")),
        Err(error) => Ok(ApiResult::failure_localized(
            503,
            None::<String>,
            error.to_string(),
            None,
            None,
        )),
    }
}

fn read_state(dir: &Path) -> Result<AppStatePayload, String> {
    // Android's Tauri PathPlugin resolves app_config_dir to Context.dataDir.
    // The UI writes this file atomically. Recovery must never create defaults,
    // regenerate device identity or overwrite a temporarily unreadable file.
    let bytes = fs::read(dir.join(APP_STATE_FILE_NAME)).map_err(|e| e.to_string())?;
    serde_json::from_slice(&bytes).map_err(|e| e.to_string())
}

/// The plugin host of this process. It shares the plugin folder and the compile
/// cache with the one in the UI process, whose changes reach it through the watcher.
fn init_plugins(dir: &Path) -> Result<(), String> {
    let state_dir = dir.to_path_buf();
    plugins::init(plugins::HostEnvironment {
        data_dir: dir.to_path_buf(),
        // Context.cacheDir
        cache_dir: dir.join("cache"),
        locale: Box::new(move || {
            read_state(&state_dir).map_or(BackendLocale::ZhCn, |state| {
                BackendLocale::from_preference(&state.locale)
            })
        }),
        events: Arc::new(|event, _payload| {
            Err(format!("{event}: the background process has no client UI"))
        }),
    })
}

fn start_from_disk(dir: &Path) -> Result<bool, String> {
    if !plugins::is_initialized() {
        init_plugins(dir)?;
    }
    let mut state = read_state(dir)?;
    state.config.api_token = crate::token_cipher::decrypt_from_storage(&state.config.api_token);
    state.config.push_mode = "realtime".to_owned();
    let details = state.config.android_reporter_notification_enabled;
    REPORTER.start(state.config, BackendLocale::from_preference(&state.locale))?;
    Ok(details)
}

#[no_mangle]
pub extern "system" fn Java_com_waken_1wa_1reporter_plugin_activity_ReporterNative_start(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    dir: JString<'_>,
    collector: JClass<'_>,
) -> jboolean {
    let result = install_service_collector(&env, collector)
        .and_then(|()| env.get_string(&dir).map(String::from))
        .map_err(|e| e.to_string())
        .and_then(|dir| start_from_disk(Path::new(&dir)));
    match result {
        Ok(details) => jboolean::from(details),
        Err(error) => {
            let _ = env.throw_new("java/lang/IllegalStateException", error);
            JNI_FALSE
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_waken_1wa_1reporter_plugin_activity_ReporterNative_wake(
    _: JNIEnv<'_>,
    _: JObject<'_>,
) {
    REPORTER.wake();
}

#[no_mangle]
pub extern "system" fn Java_com_waken_1wa_1reporter_plugin_activity_ReporterNative_stop(
    _: JNIEnv<'_>,
    _: JObject<'_>,
) {
    REPORTER.signal_stop();
}

#[no_mangle]
pub extern "system" fn Java_com_waken_1wa_1reporter_plugin_activity_ReporterNative_snapshot(
    env: JNIEnv<'_>,
    _: JObject<'_>,
) -> jstring {
    let mut snapshot = REPORTER.snapshot();
    snapshot.plugin_errors = plugins::errors();
    serde_json::to_string(&snapshot)
        .ok()
        .and_then(|json| env.new_string(json).ok())
        .map_or(std::ptr::null_mut(), JString::into_raw)
}

#[no_mangle]
pub extern "system" fn Java_com_waken_1wa_1reporter_plugin_activity_ReporterNative_status(
    env: JNIEnv<'_>,
    _: JObject<'_>,
) -> jstring {
    REPORTER
        .notification_status()
        .and_then(|status| env.new_string(status).ok())
        .map_or(std::ptr::null_mut(), JString::into_raw)
}
