use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub fn system_device_name() -> String {
    hostname::get()
        .ok()
        .and_then(|value| value.into_string().ok())
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "Waken-Wa Client".into())
}

pub fn default_device_name() -> String {
    String::new()
}

pub fn effective_device_name(value: &str) -> String {
    let normalized = value.trim();
    if normalized.is_empty() {
        system_device_name()
    } else {
        normalized.to_string()
    }
}

pub fn default_device_type() -> String {
    "desktop".into()
}

pub fn default_push_mode() -> String {
    "realtime".into()
}

pub fn default_use_system_proxy() -> bool {
    true
}

pub fn default_poll_interval_ms() -> u64 {
    30_000
}

pub fn default_heartbeat_interval_ms() -> u64 {
    60_000
}

pub fn default_performance_mode() -> String {
    "balanced".into()
}

pub struct PerformancePreset {
    pub poll_interval_ms: u64,
    pub heartbeat_interval_ms: u64,
}

pub fn performance_preset(mode: &str) -> Option<PerformancePreset> {
    match mode {
        "realtime" => Some(PerformancePreset {
            poll_interval_ms: 1_000,
            heartbeat_interval_ms: 60_000,
        }),
        "balanced" => Some(PerformancePreset {
            poll_interval_ms: 30_000,
            heartbeat_interval_ms: 60_000,
        }),
        "powersave" => Some(PerformancePreset {
            poll_interval_ms: 60_000,
            heartbeat_interval_ms: 120_000,
        }),
        _ => None,
    }
}

pub fn detect_performance_mode(poll_interval_ms: u64, heartbeat_interval_ms: u64) -> String {
    for mode in ["realtime", "balanced", "powersave"] {
        if let Some(preset) = performance_preset(mode) {
            if preset.poll_interval_ms == poll_interval_ms
                && preset.heartbeat_interval_ms == heartbeat_interval_ms
            {
                return mode.into();
            }
        }
    }
    "custom".into()
}

pub fn default_reporter_metadata_json() -> String {
    String::new()
}

pub fn default_report_foreground_app() -> bool {
    true
}

pub fn default_report_window_title() -> bool {
    true
}

pub fn default_report_media() -> bool {
    true
}

pub fn default_report_play_source() -> bool {
    true
}

pub fn default_report_media_artwork() -> bool {
    false
}

pub fn default_report_playback_app_icon() -> bool {
    false
}

pub fn default_report_media_genre() -> bool {
    false
}

pub fn default_media_play_source_rule_action() -> String {
    "block".into()
}

pub fn default_discord_application_id() -> String {
    String::new()
}

pub fn default_discord_source_id() -> String {
    String::new()
}

pub fn default_android_reporter_notification_enabled() -> bool {
    false
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientCapabilities {
    pub realtime_reporter: bool,
    pub netease_native_smtc: bool,
    pub tray: bool,
    pub platform_self_test: bool,
    pub discord_presence: bool,
    pub autostart: bool,
    pub qr_import: bool,
    pub persistent_notification: bool,
    pub updater: bool,
}

#[cfg(desktop)]
pub fn default_client_capabilities() -> ClientCapabilities {
    ClientCapabilities {
        realtime_reporter: true,
        netease_native_smtc: cfg!(all(windows, target_pointer_width = "64")),
        tray: true,
        platform_self_test: true,
        discord_presence: true,
        autostart: !cfg!(debug_assertions),
        qr_import: false,
        persistent_notification: false,
        updater: true,
    }
}

#[cfg(target_os = "android")]
pub fn default_client_capabilities() -> ClientCapabilities {
    ClientCapabilities {
        realtime_reporter: true,
        netease_native_smtc: false,
        tray: false,
        platform_self_test: true,
        discord_presence: false,
        autostart: false,
        qr_import: true,
        persistent_notification: true,
        updater: false,
    }
}

#[cfg(all(mobile, not(target_os = "android")))]
pub fn default_client_capabilities() -> ClientCapabilities {
    ClientCapabilities {
        realtime_reporter: false,
        netease_native_smtc: false,
        tray: false,
        platform_self_test: false,
        discord_presence: false,
        autostart: false,
        qr_import: false,
        persistent_notification: false,
        updater: false,
    }
}

#[cfg(not(any(desktop, mobile)))]
pub fn default_client_capabilities() -> ClientCapabilities {
    ClientCapabilities {
        realtime_reporter: false,
        netease_native_smtc: false,
        tray: false,
        platform_self_test: false,
        discord_presence: false,
        autostart: false,
        qr_import: false,
        persistent_notification: false,
        updater: false,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaPlaySourceRule {
    #[serde(default, alias = "play_source", alias = "match", alias = "value")]
    pub source: String,
    #[serde(default = "default_media_play_source_rule_action", alias = "mode")]
    pub action: String,
    #[serde(
        default,
        alias = "name",
        alias = "overrideName",
        alias = "rewrite",
        alias = "display_name"
    )]
    pub display_name: String,
    #[serde(default)]
    pub default: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NeteaseMediaSource {
    #[default]
    System,
    Native,
    Inflink,
}

fn deserialize_netease_media_source<'de, D>(deserializer: D) -> Result<NeteaseMediaSource, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum SavedSource {
        Source(NeteaseMediaSource),
        LegacySwitch(bool),
    }

    Ok(match SavedSource::deserialize(deserializer)? {
        SavedSource::Source(source) => source,
        SavedSource::LegacySwitch(true) => NeteaseMediaSource::Native,
        SavedSource::LegacySwitch(false) => NeteaseMediaSource::System,
    })
}

fn default_ai_agent_override_foreground() -> bool {
    true
}

fn default_ai_agent_character() -> String {
    "auto".into()
}

fn default_ai_agent_token_granularity() -> String {
    "rounded-k".into()
}

fn default_ai_agent_active_window_minutes() -> u32 {
    10
}

fn default_ai_agent_feast_threshold_tokens() -> u64 {
    500_000
}

fn default_ai_agent_enable_magpie_probe() -> bool {
    true
}

fn default_ai_agent_magpie_port() -> u16 {
    3425
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiAgentBridgeConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_ai_agent_override_foreground")]
    pub override_foreground_when_active: bool,
    #[serde(default)]
    pub owner_label: String,
    #[serde(default = "default_ai_agent_character")]
    pub character: String,
    #[serde(default = "default_ai_agent_token_granularity")]
    pub token_granularity: String,
    #[serde(default = "default_ai_agent_active_window_minutes")]
    pub active_window_minutes: u32,
    #[serde(default = "default_ai_agent_feast_threshold_tokens")]
    pub feast_threshold_tokens: u64,
    #[serde(default)]
    pub whale_data_dir: String,
    #[serde(default)]
    pub codex_sessions_dir: String,
    #[serde(default)]
    pub claude_projects_dir: String,
    #[serde(default = "default_ai_agent_enable_magpie_probe")]
    pub enable_magpie_probe: bool,
    #[serde(default = "default_ai_agent_magpie_port")]
    pub magpie_port: u16,
}

impl Default for AiAgentBridgeConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            override_foreground_when_active: default_ai_agent_override_foreground(),
            owner_label: String::new(),
            character: default_ai_agent_character(),
            token_granularity: default_ai_agent_token_granularity(),
            active_window_minutes: default_ai_agent_active_window_minutes(),
            feast_threshold_tokens: default_ai_agent_feast_threshold_tokens(),
            whale_data_dir: String::new(),
            codex_sessions_dir: String::new(),
            claude_projects_dir: String::new(),
            enable_magpie_probe: default_ai_agent_enable_magpie_probe(),
            magpie_port: default_ai_agent_magpie_port(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AiAgentStatusPreview {
    pub enabled: bool,
    pub active: bool,
    pub character: String,
    pub mood: String,
    pub active_sources: Vec<String>,
    pub today_tokens: Option<u64>,
    pub today_turns: u64,
    pub bowls_stacked: u8,
    pub magpie_online: bool,
    pub process_name: String,
    pub process_title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientConfig {
    #[serde(default)]
    pub ai_agent_bridge: AiAgentBridgeConfig,
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub api_token: String,
    #[serde(default)]
    pub generated_hash_key: String,
    #[serde(default = "default_use_system_proxy")]
    pub use_system_proxy: bool,
    #[serde(default)]
    pub proxy_url: String,
    #[serde(default = "default_device_name")]
    pub device: String,
    #[serde(default = "default_device_type")]
    pub device_type: String,
    #[serde(default = "default_push_mode")]
    pub push_mode: String,
    #[serde(default = "default_poll_interval_ms")]
    pub poll_interval_ms: u64,
    #[serde(default = "default_heartbeat_interval_ms")]
    pub heartbeat_interval_ms: u64,
    #[serde(default = "default_performance_mode")]
    pub performance_mode: String,
    #[serde(default = "default_reporter_metadata_json")]
    pub reporter_metadata_json: String,
    #[serde(default)]
    pub reporter_enabled: bool,
    #[serde(default = "default_report_foreground_app")]
    pub report_foreground_app: bool,
    #[serde(default = "default_report_window_title")]
    pub report_window_title: bool,
    #[serde(default = "default_report_media")]
    pub report_media: bool,
    #[serde(default = "default_report_play_source")]
    pub report_play_source: bool,
    #[serde(default = "default_report_media_artwork")]
    pub report_media_artwork: bool,
    #[serde(default = "default_report_playback_app_icon")]
    pub report_playback_app_icon: bool,
    #[serde(default = "default_report_media_genre")]
    pub report_media_genre: bool,
    #[serde(
        default,
        alias = "neteaseNativeSmtc",
        deserialize_with = "deserialize_netease_media_source"
    )]
    pub netease_media_source: NeteaseMediaSource,
    #[serde(default)]
    pub media_play_source_rules: Vec<MediaPlaySourceRule>,
    #[serde(default)]
    pub media_play_source_blocklist: Vec<String>,
    #[serde(default)]
    pub discord_enabled: bool,
    #[serde(default = "default_discord_application_id")]
    pub discord_application_id: String,
    #[serde(default = "default_discord_source_id")]
    pub discord_source_id: String,
    #[serde(default)]
    pub launch_on_startup: bool,
    /// Master switch for WASM plugins; off until the user turns it on in Settings.
    #[serde(default)]
    pub plugins_enabled: bool,
    #[serde(default = "default_android_reporter_notification_enabled")]
    pub android_reporter_notification_enabled: bool,
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            ai_agent_bridge: AiAgentBridgeConfig::default(),
            base_url: String::new(),
            api_token: String::new(),
            generated_hash_key: String::new(),
            use_system_proxy: default_use_system_proxy(),
            proxy_url: String::new(),
            device: default_device_name(),
            device_type: default_device_type(),
            push_mode: default_push_mode(),
            poll_interval_ms: default_poll_interval_ms(),
            heartbeat_interval_ms: default_heartbeat_interval_ms(),
            performance_mode: default_performance_mode(),
            reporter_metadata_json: default_reporter_metadata_json(),
            reporter_enabled: false,
            report_foreground_app: default_report_foreground_app(),
            report_window_title: default_report_window_title(),
            report_media: default_report_media(),
            report_play_source: default_report_play_source(),
            report_media_artwork: default_report_media_artwork(),
            report_playback_app_icon: default_report_playback_app_icon(),
            report_media_genre: default_report_media_genre(),
            netease_media_source: NeteaseMediaSource::System,
            media_play_source_rules: Vec::new(),
            media_play_source_blocklist: Vec::new(),
            discord_enabled: false,
            discord_application_id: default_discord_application_id(),
            discord_source_id: default_discord_source_id(),
            launch_on_startup: false,
            plugins_enabled: false,
            android_reporter_notification_enabled: default_android_reporter_notification_enabled(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentPreset {
    pub process_name: String,
    pub process_title: Option<String>,
    pub media_title: Option<String>,
    pub media_singer: Option<String>,
    pub last_used_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AppStatePayload {
    #[serde(default)]
    pub config: ClientConfig,
    #[serde(default)]
    pub recent_presets: Vec<RecentPreset>,
    #[serde(default)]
    pub onboarding_dismissed: bool,
    #[serde(default)]
    pub locale: String,
    #[serde(default)]
    pub reporter_config_prompt_handled: bool,
    #[serde(default)]
    pub verified_generated_hash_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivityPayload {
    #[serde(rename = "generatedHashKey", alias = "generated_hash_key")]
    pub generated_hash_key: String,
    #[serde(rename = "process_name", alias = "processName")]
    pub process_name: String,
    #[serde(rename = "device", default)]
    pub device: Option<String>,
    #[serde(rename = "process_title", alias = "processTitle", default)]
    pub process_title: Option<String>,
    #[serde(rename = "persist_minutes", alias = "persistMinutes", default)]
    pub persist_minutes: Option<i64>,
    #[serde(rename = "battery_level", alias = "batteryLevel", default)]
    pub battery_level: Option<i64>,
    #[serde(rename = "is_charging", alias = "isCharging", default)]
    pub is_charging: Option<bool>,
    #[serde(rename = "device_type", alias = "deviceType", default)]
    pub device_type: Option<String>,
    #[serde(rename = "push_mode", alias = "pushMode", default)]
    pub push_mode: Option<String>,
    #[serde(rename = "metadata", default)]
    pub metadata: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InspirationEntryCreateInput {
    pub title: String,
    pub content: String,
    pub content_lexical: Option<String>,
    pub image_data_url: Option<String>,
    pub generated_hash_key: Option<String>,
    pub attach_current_status: Option<bool>,
    pub pre_computed_status_snapshot: Option<String>,
    pub attach_status_device_hash: Option<String>,
    pub attach_status_activity_key: Option<String>,
    pub attach_status_include_device_info: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedIntegrationConfig {
    pub report_endpoint: Option<String>,
    pub token: Option<String>,
    pub token_name: Option<String>,
    pub device_name: Option<String>,
    pub raw: Map<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiError {
    pub status: u16,
    pub message: String,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub params: Option<Value>,
    pub details: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiResult<T> {
    pub success: bool,
    pub status: u16,
    pub data: Option<T>,
    pub error: Option<ApiError>,
}

impl<T> ApiResult<T> {
    pub fn success(status: u16, data: T) -> Self {
        Self {
            success: true,
            status,
            data: Some(data),
            error: None,
        }
    }

    pub fn failure_localized<S>(
        status: u16,
        code: Option<S>,
        message: impl Into<String>,
        params: Option<Value>,
        details: Option<Value>,
    ) -> Self
    where
        S: Into<String>,
    {
        Self {
            success: false,
            status,
            data: None,
            error: Some(ApiError {
                status,
                message: message.into(),
                code: code.map(Into::into),
                params,
                details,
            }),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalizedTextEntry {
    pub text: String,
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub params: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ReporterActivity {
    #[serde(default)]
    pub process_name: String,
    #[serde(default)]
    pub process_title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub screen_locked: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub screen_interactive: Option<bool>,
    #[serde(default)]
    pub updated_at: Option<String>,
    #[serde(default)]
    pub media_cover_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReporterLogEntry {
    pub id: String,
    pub timestamp: String,
    pub level: String,
    pub title: String,
    pub detail: String,
    #[serde(default)]
    pub title_key: Option<String>,
    #[serde(default)]
    pub title_params: Option<Value>,
    #[serde(default)]
    pub detail_key: Option<String>,
    #[serde(default)]
    pub detail_params: Option<Value>,
    pub payload: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct RealtimeReporterSnapshot {
    #[serde(default)]
    pub running: bool,
    #[serde(default)]
    pub logs: Vec<ReporterLogEntry>,
    #[serde(default)]
    pub current_activity: Option<ReporterActivity>,
    #[serde(default)]
    pub last_heartbeat_at: Option<String>,
    #[serde(default)]
    pub last_error: Option<String>,
    #[serde(default)]
    pub last_pending_approval_message: Option<String>,
    #[serde(default)]
    pub last_pending_approval_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DiscordPresenceSnapshot {
    #[serde(default)]
    pub running: bool,
    #[serde(default)]
    pub connected: bool,
    #[serde(default)]
    pub last_sync_at: Option<String>,
    #[serde(default)]
    pub last_error: Option<String>,
    #[serde(default)]
    pub current_summary: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AndroidPermissionStatus {
    #[serde(default)]
    pub usage_access_granted: bool,
    #[serde(default)]
    pub notification_listener_granted: bool,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformProbeResult {
    pub success: bool,
    pub summary: String,
    pub detail: String,
    #[serde(default)]
    pub guidance: Vec<String>,
    #[serde(default)]
    pub summary_key: Option<String>,
    #[serde(default)]
    pub summary_params: Option<Value>,
    #[serde(default)]
    pub detail_key: Option<String>,
    #[serde(default)]
    pub detail_params: Option<Value>,
    #[serde(default)]
    pub guidance_entries: Vec<LocalizedTextEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformSelfTestResult {
    pub platform: String,
    pub foreground: PlatformProbeResult,
    pub window_title: PlatformProbeResult,
    pub media: PlatformProbeResult,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExistingReporterConfig {
    pub found: bool,
    pub path: Option<String>,
    pub config: Option<ClientConfig>,
}
