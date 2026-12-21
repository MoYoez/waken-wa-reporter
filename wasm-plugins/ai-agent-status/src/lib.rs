//! AI agent status: reads local usage of Claude Code, Codex, and Whale, and
//! reports it as your status while an AI tool is active.
//!
//! - `provide` (every `interval_ms`) collects usage, replaces the foreground
//!   status while an agent is active, and pushes a `preview` event to the UI
//! - `metadata` attaches the sanitized usage as `aiAgent`, plus a plugin card
//!   (`plugins.ai-agent-status.display`) when the server declares plugin display support
//! - `on_message` answers `preview` requests from `ui/settings.js`

mod bridge;
mod config;

use std::sync::Mutex;

use extism_pdk::*;
use serde_json::{json, Value};

#[host_fn]
extern "ExtismHost" {
    fn waken_emit(input: String) -> String;
}

/// The overlay from the last `provide` call, reused by `metadata` on every sample.
static LAST: Mutex<Option<bridge::AiAgentOverlay>> = Mutex::new(None);

fn collect() -> Result<bridge::AiAgentOverlay, Error> {
    Ok(bridge::collect_ai_agent_overlay(
        &config::AiAgentBridgeConfig::load()?,
        config::BackendLocale::load()?,
    ))
}

/// No AI status while the screen is locked, as with the built-in bridge before.
fn screen_away(sample: &Value) -> bool {
    sample["screen_locked"] == true || sample["screen_interactive"] == false
}

#[plugin_fn]
pub fn provide(Json(sample): Json<Value>) -> FnResult<Json<Value>> {
    let mut last = LAST.lock().unwrap();
    if screen_away(&sample) {
        *last = None;
        return Ok(Json(Value::Null));
    }
    let overlay = collect()?;
    unsafe { waken_emit(json!({ "method": "preview", "params": overlay.preview }).to_string()) }?;
    let replace = overlay.preview.active
        && config::AiAgentBridgeConfig::load()?.override_foreground_when_active;
    let status = if replace {
        json!({
            "process_name": overlay.preview.process_name,
            "process_title": overlay.preview.process_title,
        })
    } else {
        Value::Null
    };
    *last = Some(overlay);
    Ok(Json(status))
}

#[plugin_fn]
pub fn metadata(Json(sample): Json<Value>) -> FnResult<Json<Value>> {
    let last = LAST.lock().unwrap();
    let active = last
        .as_ref()
        .filter(|overlay| overlay.preview.active && !screen_away(&sample));
    // Older servers know only `aiAgent`; newer ones also render the card once it is registered.
    let supports_cards = sample["server"]["pluginDisplay"].is_object();
    Ok(Json(match active {
        Some(overlay) if supports_cards => json!({
            "aiAgent": overlay.metadata_value,
            "plugins": {
                "ai-agent-status": {
                    "display": overlay.display,
                    "todayTokens": overlay.preview.today_tokens,
                    "todayTurns": overlay.preview.today_turns,
                }
            }
        }),
        Some(overlay) => json!({ "aiAgent": overlay.metadata_value }),
        None => Value::Null,
    }))
}

#[plugin_fn]
pub fn on_message(Json(message): Json<Value>) -> FnResult<Json<Value>> {
    Ok(Json(match message["method"].as_str() {
        Some("preview") => json!({ "result": collect()?.preview }),
        _ => json!({ "error": { "message": format!("unknown method: {}", message["method"]) } }),
    }))
}
