use std::{fs, path::PathBuf};

use tauri::{AppHandle, Manager};
use uuid::Uuid;

use crate::models::{ClientConfig, ExistingReporterConfig};

#[derive(serde::Deserialize)]
struct ReporterConfigFile {
    #[serde(default)]
    base_url: String,
    #[serde(default)]
    api_token: String,
    #[serde(default)]
    device_name: String,
    #[serde(default)]
    generated_hash_key: String,
    #[serde(default)]
    poll_interval_ms: Option<u64>,
    #[serde(default)]
    heartbeat_interval_ms: Option<u64>,
    #[serde(default)]
    metadata: Option<serde_json::Map<String, serde_json::Value>>,
}

fn reporter_config_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|error| format!("无法获取应用配置目录：{error}"))?;

    let base = dir
        .parent()
        .ok_or_else(|| "无法定位用户配置目录。".to_string())?;

    Ok(base.join("waken-wa").join("config.json"))
}

pub fn discover_existing_reporter_config(
    app: &AppHandle,
) -> Result<ExistingReporterConfig, String> {
    let path = reporter_config_path(app)?;
    if !path.exists() {
        return Ok(ExistingReporterConfig {
            found: false,
            path: Some(path.display().to_string()),
            config: None,
        });
    }

    let content =
        fs::read_to_string(&path).map_err(|error| format!("读取 reporter 配置失败：{error}"))?;
    let parsed: ReporterConfigFile = serde_json::from_str(&content)
        .map_err(|error| format!("解析 reporter 配置失败：{error}"))?;

    let metadata_json = parsed
        .metadata
        .map(serde_json::Value::Object)
        .and_then(|value| serde_json::to_string_pretty(&value).ok())
        .unwrap_or_else(crate::models::default_reporter_metadata_json);

    let poll_interval_ms = parsed
        .poll_interval_ms
        .unwrap_or_else(crate::models::default_poll_interval_ms);
    let heartbeat_interval_ms = parsed
        .heartbeat_interval_ms
        .unwrap_or_else(crate::models::default_heartbeat_interval_ms);
    let performance_mode =
        crate::models::detect_performance_mode(poll_interval_ms, heartbeat_interval_ms);

    Ok(ExistingReporterConfig {
        found: true,
        path: Some(path.display().to_string()),
        config: Some(ClientConfig {
            ai_agent_bridge: crate::models::AiAgentBridgeConfig::default(),
            base_url: parsed.base_url.trim_end_matches('/').to_string(),
            api_token: parsed.api_token,
            generated_hash_key: if parsed.generated_hash_key.trim().is_empty() {
                format!("wwd-{}", Uuid::new_v4())
            } else {
                parsed.generated_hash_key
            },
            use_system_proxy: crate::models::default_use_system_proxy(),
            proxy_url: String::new(),
            device: if parsed.device_name.trim().is_empty() {
                crate::models::default_device_name()
            } else {
                parsed.device_name
            },
            device_type: crate::models::default_device_type(),
            push_mode: crate::models::default_push_mode(),
            poll_interval_ms,
            heartbeat_interval_ms,
            performance_mode,
            reporter_metadata_json: metadata_json,
            reporter_enabled: false,
            report_foreground_app: crate::models::default_report_foreground_app(),
            report_window_title: crate::models::default_report_window_title(),
            report_media: crate::models::default_report_media(),
            report_play_source: crate::models::default_report_play_source(),
            report_media_artwork: crate::models::default_report_media_artwork(),
            report_playback_app_icon: crate::models::default_report_playback_app_icon(),
            report_media_genre: crate::models::default_report_media_genre(),
            netease_media_source: crate::models::NeteaseMediaSource::System,
            media_play_source_rules: Vec::new(),
            media_play_source_blocklist: Vec::new(),
            discord_enabled: false,
            discord_application_id: crate::models::default_discord_application_id(),
            discord_source_id: crate::models::default_discord_source_id(),
            launch_on_startup: false,
            plugins_enabled: false,
            android_reporter_notification_enabled:
                crate::models::default_android_reporter_notification_enabled(),
        }),
    })
}
