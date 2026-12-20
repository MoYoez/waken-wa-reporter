//! Settings from `plugin.yaml` plus the values the host adds (`waken.*`),
//! read through the Extism config API.

use std::time::{SystemTime, UNIX_EPOCH};

use extism_pdk::{config, Error};

/// Same fields the built-in bridge used, so `bridge.rs` keeps its logic.
pub struct AiAgentBridgeConfig {
    pub enabled: bool,
    pub override_foreground_when_active: bool,
    pub owner_label: String,
    pub character: String,
    pub token_granularity: String,
    pub active_window_minutes: u32,
    pub feast_threshold_tokens: u64,
    pub enable_magpie_probe: bool,
    pub magpie_port: u16,
}

/// Mirrors the defaults in `plugin.yaml`; the default port means "use Whale's port".
impl Default for AiAgentBridgeConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            override_foreground_when_active: true,
            owner_label: String::new(),
            character: "auto".into(),
            token_granularity: "rounded-k".into(),
            active_window_minutes: 10,
            feast_threshold_tokens: 500_000,
            enable_magpie_probe: true,
            magpie_port: 3425,
        }
    }
}

fn value(key: &str) -> Result<String, Error> {
    config::get(key)?.ok_or_else(|| Error::msg(format!("missing config: {key}")))
}

/// Extism passes an empty config string to the plugin as a missing value.
fn text(key: &str) -> Result<String, Error> {
    Ok(config::get(key)?.unwrap_or_default())
}

fn number(key: &str) -> Result<f64, Error> {
    Ok(value(key)?.parse::<f64>()?)
}

impl AiAgentBridgeConfig {
    pub fn load() -> Result<Self, Error> {
        Ok(Self {
            enabled: true,
            override_foreground_when_active: value("override_foreground")? == "true",
            owner_label: text("owner_label")?,
            character: value("character")?,
            token_granularity: value("token_granularity")?,
            active_window_minutes: number("active_window_minutes")? as u32,
            feast_threshold_tokens: number("feast_threshold_tokens")? as u64,
            enable_magpie_probe: value("enable_magpie_probe")? == "true",
            magpie_port: number("magpie_port")? as u16,
        })
    }
}

#[derive(Clone, Copy)]
pub enum BackendLocale {
    ZhCn,
    EnUs,
}

impl BackendLocale {
    pub fn load() -> Result<Self, Error> {
        Ok(if value("waken.locale")? == "en-US" {
            Self::EnUs
        } else {
            Self::ZhCn
        })
    }

    pub fn is_en(self) -> bool {
        matches!(self, Self::EnUs)
    }
}

/// WASI has no time zone database; the host passes the local offset so
/// "today" means the user's day.
pub fn utc_offset_ms() -> i64 {
    let minutes: i64 = value("waken.utc_offset_minutes")
        .and_then(|text| Ok(text.parse::<i64>()?))
        .expect("the host sets waken.utc_offset_minutes");
    minutes * 60_000
}

pub fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the clock is after 1970")
        .as_millis() as i64
}
