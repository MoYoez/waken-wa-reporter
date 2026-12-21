//! Meeting card: while a meeting app is in front, the status becomes "In a
//! meeting" (the meeting title and attendees never leave the machine), and a
//! plugin card shows how long the meeting has been going.

use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use extism_pdk::*;
use serde_json::{json, Value};

const PLUGIN_ID: &str = "meeting-card";

const MEETING_APPS: [(&str, &str); 6] = [
    ("zoom", "Zoom"),
    ("teams", "Microsoft Teams"),
    ("ms-teams", "Microsoft Teams"),
    ("wemeetapp", "腾讯会议"),
    ("webex", "Webex"),
    ("facetime", "FaceTime"),
];

/// The meeting app seen by `transform` and when it came to the front; `metadata` reads it.
static MEETING: Mutex<Option<(&'static str, u64)>> = Mutex::new(None);

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or_default()
}

fn meeting_app(process: &str) -> Option<&'static str> {
    let name = process.to_lowercase();
    let name = name.trim_end_matches(".exe");
    MEETING_APPS
        .iter()
        .find(|(id, _)| *id == name)
        .map(|(_, label)| *label)
}

fn english() -> Result<bool, Error> {
    Ok(config::get("waken.locale")?.as_deref() == Some("en-US"))
}

#[plugin_fn]
pub fn transform(Json(sample): Json<Value>) -> FnResult<Json<Value>> {
    let app = meeting_app(sample["process_name"].as_str().unwrap_or_default());
    let mut meeting = MEETING.lock().unwrap();
    *meeting = app.map(|app| match *meeting {
        Some((current, since)) if current == app => (app, since),
        _ => (app, now()),
    });
    Ok(Json(match app {
        Some(app) => json!({
            "process_name": if english()? { "In a meeting" } else { "会议中" },
            "process_title": app,
        }),
        None => Value::Null,
    }))
}

#[plugin_fn]
pub fn metadata(Json(sample): Json<Value>) -> FnResult<Json<Value>> {
    let Some((app, since)) = *MEETING.lock().unwrap() else {
        return Ok(Json(Value::Null));
    };
    if !sample["server"]["pluginDisplay"].is_object() {
        return Ok(Json(Value::Null));
    }
    let minutes = now().saturating_sub(since) / 60;
    let (text, detail) = if english()? {
        (
            "In a meeting".to_string(),
            format!("{app}, {minutes} min so far"),
        )
    } else {
        (
            "正在开会".to_string(),
            format!("{app}，已开 {minutes} 分钟"),
        )
    };
    Ok(Json(json!({
        "plugins": {
            PLUGIN_ID: {
                "display": { "card": "meeting", "rows": [{ "icon": "video", "text": text, "detail": detail }] },
                "app": app,
                "minutes": minutes,
            }
        }
    })))
}
