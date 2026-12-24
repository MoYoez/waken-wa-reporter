use std::time::Duration;

use reqwest::blocking::Client;
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE};
use reqwest::StatusCode;
use serde_json::{json, Map, Value};

use crate::{
    backend_locale::BackendLocale,
    http_client::{build_blocking_client, format_reqwest_error},
    models::{effective_device_name, ActivityPayload, ClientConfig, MediaPlaySourceRule},
    platform::{ForegroundSnapshot, MediaInfo},
};

use super::messages::{
    format_error, pending_approval_default, reporter_config_api_token_missing,
    reporter_config_base_url_missing, reporter_config_generated_hash_key_missing,
    server_failure_default, server_status_error,
};

pub(super) enum PostActivityResult {
    /// A plugin's `before_action` cancelled the report before it was sent.
    #[cfg_attr(target_os = "ios", allow(dead_code))]
    Cancelled,
    Success {
        media_cover_url: Option<String>,
        response_text: String,
    },
    PendingApproval {
        message: String,
        approval_url: Option<String>,
        response_text: String,
    },
}

pub(super) fn validate_reporter_config(
    config: &ClientConfig,
    locale: BackendLocale,
) -> Result<(), String> {
    if config.base_url.trim().is_empty() {
        return Err(reporter_config_base_url_missing(locale));
    }
    if config.api_token.trim().is_empty() {
        return Err(reporter_config_api_token_missing(locale));
    }
    if config.generated_hash_key.trim().is_empty() {
        return Err(reporter_config_generated_hash_key_missing(locale));
    }
    Ok(())
}

pub(super) fn config_is_ready(config: &ClientConfig) -> bool {
    validate_reporter_config(config, BackendLocale::ZhCn).is_ok()
}

pub(super) fn build_http_client(
    config: &ClientConfig,
    locale: BackendLocale,
) -> Result<Client, String> {
    build_blocking_client(
        concat!("waken-wa-tauri-reporter/", env!("CARGO_PKG_VERSION")),
        Some(Duration::from_secs(15)),
        config.use_system_proxy,
        &config.proxy_url,
        locale,
    )
}

pub(super) fn parse_reporter_metadata(
    input: &str,
    locale: BackendLocale,
) -> Result<Map<String, Value>, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Ok(Map::new());
    }

    match serde_json::from_str::<Value>(trimmed) {
        Ok(Value::Object(map)) => Ok(map),
        Ok(_) => Err(if locale.is_en() {
            "Reporter metadata must be a JSON object.".into()
        } else {
            "实时上报元数据必须是 JSON 对象。".into()
        }),
        Err(error) => Err(format_error(
            locale,
            "解析实时上报元数据失败",
            "Failed to parse reporter metadata",
            error,
        )),
    }
}

pub(super) fn build_payload(
    config: &ClientConfig,
    snapshot: &ForegroundSnapshot,
    media: &MediaInfo,
    mut metadata: Map<String, Value>,
) -> ActivityPayload {
    const SCREEN_LOCKED_METADATA_KEY: &str = "screen_locked";
    const SCREEN_INTERACTIVE_METADATA_KEY: &str = "screen_interactive";

    if let (Some(locked), Some(interactive)) = (snapshot.screen_locked, snapshot.screen_interactive)
    {
        metadata.insert(SCREEN_LOCKED_METADATA_KEY.into(), Value::Bool(locked));
        metadata.insert(
            SCREEN_INTERACTIVE_METADATA_KEY.into(),
            Value::Bool(interactive),
        );
    }
    let power_info = crate::platform::get_device_power_info_for_reporting().unwrap_or_default();
    let play_source = media.source_app_id.trim().to_string();
    let source_rule_match = (!play_source.is_empty())
        .then(|| find_media_source_rule(config, &play_source))
        .flatten();
    let media_blocked = source_rule_match
        .as_ref()
        .is_some_and(|rule_match| rule_match.action == "block");
    let play_source_name = source_rule_match
        .as_ref()
        .filter(|rule_match| rule_match.action == "rename")
        .map(|rule_match| rule_match.display_name.trim())
        .filter(|display_name| !display_name.is_empty())
        .or_else(|| {
            let source_app_name = media.source_app_name.trim();
            (!source_app_name.is_empty()).then_some(source_app_name)
        })
        .unwrap_or(play_source.as_str())
        .to_string();
    let media = if media_blocked {
        MediaInfo::default()
    } else {
        media.clone()
    };

    if config.report_media {
        if let Some(media_map) = media.as_metadata_map(config.report_media_genre) {
            metadata.insert("media".into(), Value::Object(media_map));
        }
    }

    if config.report_play_source && !play_source.is_empty() && !metadata.contains_key("play_source")
    {
        metadata.insert("play_source".into(), Value::String(play_source));
    }

    if config.report_play_source
        && !play_source_name.is_empty()
        && !metadata.contains_key("play_source_name")
    {
        metadata.insert("play_source_name".into(), Value::String(play_source_name));
    }

    ActivityPayload {
        generated_hash_key: config.generated_hash_key.trim().to_string(),
        process_name: if config.report_foreground_app || !snapshot.process_name.is_empty() {
            snapshot.process_name.clone()
        } else {
            String::new()
        },
        device: Some(effective_device_name(&config.device)),
        process_title: if config.report_window_title || !snapshot.process_title.is_empty() {
            Some(snapshot.process_title.clone()).filter(|value| !value.is_empty())
        } else {
            None
        },
        persist_minutes: None,
        battery_level: power_info.battery_level,
        is_charging: power_info.is_charging,
        device_type: Some(config.device_type.trim().to_string()).filter(|value| !value.is_empty()),
        push_mode: Some(config.push_mode.trim().to_string()).filter(|value| !value.is_empty()),
        metadata: (!metadata.is_empty()).then_some(Value::Object(metadata)),
    }
}

struct MediaSourceRuleMatch {
    action: &'static str,
    display_name: String,
}

fn find_media_source_rule(config: &ClientConfig, source: &str) -> Option<MediaSourceRuleMatch> {
    let normalized_source = normalize_media_source(source);
    if let Some(rule) = config
        .media_play_source_rules
        .iter()
        .find(|rule| normalize_media_source(&rule.source) == normalized_source)
    {
        return Some(MediaSourceRuleMatch {
            action: media_source_rule_action(rule),
            display_name: rule.display_name.trim().to_string(),
        });
    }

    config
        .media_play_source_blocklist
        .iter()
        .any(|legacy_source| normalize_media_source(legacy_source) == normalized_source)
        .then(|| MediaSourceRuleMatch {
            action: "block",
            display_name: String::new(),
        })
}

fn media_source_rule_action(rule: &MediaPlaySourceRule) -> &'static str {
    if rule.action.trim().eq_ignore_ascii_case("rename")
        || rule.action.trim().eq_ignore_ascii_case("rewrite")
    {
        "rename"
    } else {
        "block"
    }
}

fn normalize_media_source(value: &str) -> String {
    value.trim().to_ascii_lowercase()
}

/// What the server supports, from `data.capabilities` of /api/activity/verify. Older servers
/// do not send it; plugins then get `server: null`. An error means the server did not answer the
/// question: it was unreachable, failed, or the device is not approved yet (202).
/// iOS builds do not run plugins.
#[cfg_attr(target_os = "ios", allow(dead_code))]
pub(super) fn fetch_server_capabilities(
    client: &Client,
    config: &ClientConfig,
) -> Result<Option<Value>, String> {
    let url = format!(
        "{}/api/activity/verify",
        config.base_url.trim_end_matches('/')
    );
    let body = json!({
        "generatedHashKey": config.generated_hash_key.trim(),
        "device": effective_device_name(&config.device),
        "deviceType": config.device_type.trim(),
    });
    let response = client
        .post(url)
        .header(AUTHORIZATION, format!("Bearer {}", config.api_token.trim()))
        .json(&body)
        .send()
        .map_err(|error| error.to_string())?;
    match response.status() {
        StatusCode::OK => {
            let payload: Value = response.json().map_err(|error| error.to_string())?;
            Ok(payload.pointer("/data/capabilities").cloned())
        }
        // Servers without this endpoint.
        StatusCode::NOT_FOUND => Ok(None),
        status => Err(status.to_string()),
    }
}

pub(super) fn post_activity_blocking(
    client: &Client,
    config: &ClientConfig,
    payload: &ActivityPayload,
    locale: BackendLocale,
) -> Result<PostActivityResult, String> {
    let body = serde_json::to_value(payload).map_err(|error| {
        format_error(
            locale,
            "序列化上报数据失败",
            "Failed to encode report payload",
            error,
        )
    })?;
    let url = format!("{}/api/activity", config.base_url.trim_end_matches('/'));

    let response = client
        .post(url)
        .header(CONTENT_TYPE, "application/json")
        .header(AUTHORIZATION, format!("Bearer {}", config.api_token.trim()))
        .json(&body)
        .send()
        .map_err(|error| format_reqwest_error(locale, "请求失败", "Request failed", &error))?;

    let status = response.status().as_u16();
    let text = response.text().map_err(|error| {
        format_reqwest_error(locale, "读取响应失败", "Failed to read response", &error)
    })?;
    if status >= 400 {
        return Err(server_status_error(locale, status, text.trim()));
    }

    let parsed = serde_json::from_str::<Value>(&text).unwrap_or_else(|_| json!({ "raw": text }));
    let success = parsed
        .get("success")
        .and_then(Value::as_bool)
        .unwrap_or(true);

    if status == 202
        && parsed
            .get("pending")
            .and_then(Value::as_bool)
            .unwrap_or(false)
    {
        let message = parsed
            .get("error")
            .and_then(Value::as_str)
            .or_else(|| parsed.get("message").and_then(Value::as_str))
            .map_or_else(|| pending_approval_default(locale), str::to_string);
        let approval_url = parsed
            .get("approvalUrl")
            .and_then(Value::as_str)
            .map(str::to_string);
        return Ok(PostActivityResult::PendingApproval {
            message,
            approval_url,
            response_text: text,
        });
    }

    if !success {
        return Err(parsed
            .get("error")
            .and_then(Value::as_str)
            .or_else(|| parsed.get("message").and_then(Value::as_str))
            .map_or_else(|| server_failure_default(locale), str::to_string));
    }

    Ok(PostActivityResult::Success {
        media_cover_url: parsed
            .get("data")
            .and_then(|d| d.get("metadata"))
            .and_then(|m| m.get("media"))
            .and_then(|media| media.get("coverUrl"))
            .and_then(Value::as_str)
            .map(str::to_string),
        response_text: text,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn media_with_genre() -> MediaInfo {
        MediaInfo {
            title: "Song".into(),
            artist: "Artist".into(),
            genre: "NCM-123".into(),
            ..MediaInfo::default()
        }
    }

    fn media_with_source() -> MediaInfo {
        MediaInfo {
            title: "Song".into(),
            artist: "Artist".into(),
            source_app_id: "cloudmusic.exe".into(),
            source_app_name: "NetEase Cloud Music".into(),
            ..MediaInfo::default()
        }
    }

    fn snapshot() -> ForegroundSnapshot {
        ForegroundSnapshot {
            process_name: "player.exe".into(),
            process_title: "Player".into(),
            screen_locked: None,
            screen_interactive: None,
            do_not_disturb: None,
        }
    }

    fn payload_media(config: &ClientConfig) -> Value {
        build_payload(config, &snapshot(), &media_with_genre(), Map::new())
            .metadata
            .and_then(|metadata| metadata.get("media").cloned())
            .expect("media metadata")
    }

    #[test]
    fn preserves_ai_agent_alongside_media_and_foreground() {
        let config = ClientConfig {
            report_media: true,
            ..ClientConfig::default()
        };
        let agent = json!({"character": "gpt", "sanitized": true});
        let mut metadata = Map::new();
        metadata.insert("aiAgent".into(), agent.clone());
        let payload = build_payload(&config, &snapshot(), &media_with_source(), metadata);
        assert_eq!(payload.process_name, "player.exe");
        assert_eq!(payload.process_title.as_deref(), Some("Player"));
        let metadata = payload.metadata.unwrap();
        assert_eq!(metadata["aiAgent"], agent);
        assert_eq!(metadata["media"]["title"], "Song");
    }

    #[test]
    fn omits_media_genre_unless_enabled() {
        let config = ClientConfig {
            report_media: true,
            report_media_genre: false,
            ..ClientConfig::default()
        };

        assert!(payload_media(&config).get("genre").is_none());
    }

    #[test]
    fn includes_media_genre_when_enabled() {
        let config = ClientConfig {
            report_media: true,
            report_media_genre: true,
            ..ClientConfig::default()
        };

        assert_eq!(
            payload_media(&config).get("genre").and_then(Value::as_str),
            Some("NCM-123"),
        );
    }

    #[test]
    fn includes_resolved_play_source_name_without_rule() {
        let config = ClientConfig {
            report_media: true,
            report_play_source: true,
            ..ClientConfig::default()
        };

        let metadata = build_payload(&config, &snapshot(), &media_with_source(), Map::new())
            .metadata
            .expect("metadata");

        assert_eq!(
            metadata.get("play_source").and_then(Value::as_str),
            Some("cloudmusic.exe"),
        );
        assert_eq!(
            metadata.get("play_source_name").and_then(Value::as_str),
            Some("NetEase Cloud Music"),
        );
    }

    #[test]
    fn rename_rule_preserves_raw_play_source_and_sets_display_name() {
        let config = ClientConfig {
            report_media: true,
            report_play_source: true,
            media_play_source_rules: vec![MediaPlaySourceRule {
                source: "cloudmusic.exe".into(),
                action: "rename".into(),
                display_name: "NetEase Cloud Music".into(),
                default: false,
            }],
            ..ClientConfig::default()
        };

        let metadata = build_payload(&config, &snapshot(), &media_with_source(), Map::new())
            .metadata
            .expect("metadata");

        assert_eq!(
            metadata.get("play_source").and_then(Value::as_str),
            Some("cloudmusic.exe"),
        );
        assert_eq!(
            metadata.get("play_source_name").and_then(Value::as_str),
            Some("NetEase Cloud Music"),
        );
    }
}
