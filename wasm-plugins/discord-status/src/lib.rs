//! Discord status: mirrors each accepted report to Discord Rich Presence.
//!
//! Discord desktop listens on a local pipe (`discord-ipc-0` … `discord-ipc-9`).
//! The plugin reaches it through the IPC Bridge host functions and speaks
//! Discord's RPC framing itself: `[opcode: u32 LE][length: u32 LE][JSON]`.
//! The connection lives as long as the plugin; when the client exits or the
//! plugin is turned off, the pipe closes and Discord clears the status.

use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use extism_pdk::*;
use serde_json::{json, Value};

#[host_fn]
extern "ExtismHost" {
    fn waken_ipc_open(input: String) -> String;
    fn waken_ipc_write(input: String) -> String;
    fn waken_ipc_read(input: String) -> String;
    fn waken_ipc_close(input: String) -> String;
}

const OP_HANDSHAKE: u32 = 0;
const OP_FRAME: u32 = 1;
const OP_CLOSE: u32 = 2;
const PIPE_COUNT: u32 = 10;
/// Discord answers within milliseconds; two waits must fit the 2-second call limit.
const READ_TIMEOUT_MS: u64 = 500;
/// Discord rejects `details` and `state` outside 2–128 characters.
const MAX_LINE_CHARS: usize = 128;
const FALLBACK_DETAILS: &str = "Waken-Wa";

struct Session {
    handle: u64,
    client_id: String,
    /// What is shown now; `started_at` restarts when it changes.
    shown: String,
    started_at: u128,
    nonce: u64,
}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);

type HostCall = unsafe fn(String) -> Result<String, Error>;

/// User-facing messages follow the client language (`waken.locale`).
fn message(zh: &str, en: &str) -> Error {
    let english = config::get("waken.locale").ok().flatten().as_deref() == Some("en-US");
    Error::msg(if english { en } else { zh }.to_string())
}

/// Calls an IPC Bridge host function and unwraps `{"result"}` / `{"error"}`.
fn bridge(call: HostCall, request: Value) -> Result<Value, Error> {
    let response: Value = serde_json::from_str(&unsafe { call(request.to_string()) }?)?;
    match response.get("error") {
        Some(error) => Err(Error::msg(
            error["message"].as_str().unwrap_or_default().to_string(),
        )),
        None => Ok(response["result"].clone()),
    }
}

fn send(handle: u64, op: u32, body: &Value) -> Result<(), Error> {
    let json = body.to_string();
    let mut frame = Vec::with_capacity(8 + json.len());
    frame.extend_from_slice(&op.to_le_bytes());
    frame.extend_from_slice(&(json.len() as u32).to_le_bytes());
    frame.extend_from_slice(json.as_bytes());
    let data = base64::engine::general_purpose::STANDARD.encode(frame);
    bridge(waken_ipc_write, json!({ "handle": handle, "data": data }))?;
    Ok(())
}

/// Reads one frame; it may arrive in several pieces.
fn receive(handle: u64) -> Result<Value, Error> {
    let mut buffer = Vec::new();
    loop {
        let data = bridge(
            waken_ipc_read,
            json!({ "handle": handle, "timeout_ms": READ_TIMEOUT_MS }),
        )?;
        let text = data
            .as_str()
            .ok_or_else(|| message("Discord 没有响应", "Discord did not answer"))?;
        buffer.extend(base64::engine::general_purpose::STANDARD.decode(text)?);
        if buffer.len() < 8 {
            continue;
        }
        let op = u32::from_le_bytes(buffer[0..4].try_into()?);
        let length = u32::from_le_bytes(buffer[4..8].try_into()?) as usize;
        if buffer.len() < 8 + length {
            continue;
        }
        let body: Value = serde_json::from_slice(&buffer[8..8 + length])?;
        if op == OP_CLOSE {
            return Err(message(
                "Discord 关闭了连接",
                "Discord closed the connection",
            ));
        }
        if body["evt"] == "ERROR" {
            let detail = body["data"]["message"].as_str().unwrap_or_default();
            return Err(Error::msg(format!(
                "{}: {detail}",
                message("Discord 返回错误", "Discord returned an error")
            )));
        }
        return Ok(body);
    }
}

fn connect(client_id: &str) -> Result<Session, Error> {
    for index in 0..PIPE_COUNT {
        let opened = bridge(
            waken_ipc_open,
            json!({ "endpoint": format!("discord-ipc-{index}") }),
        );
        let handle = match opened {
            Ok(handle) => handle
                .as_u64()
                .ok_or_else(|| Error::msg("waken_ipc_open returned no handle"))?,
            // No pipe with this number; Discord takes the first free one.
            Err(_) => continue,
        };
        let ready = send(
            handle,
            OP_HANDSHAKE,
            &json!({ "v": 1, "client_id": client_id }),
        )
        .and_then(|()| receive(handle));
        return match ready {
            Ok(_) => Ok(Session {
                handle,
                client_id: client_id.to_string(),
                shown: String::new(),
                started_at: 0,
                nonce: 0,
            }),
            Err(error) => {
                bridge(waken_ipc_close, json!({ "handle": handle }))?;
                Err(error)
            }
        };
    }
    Err(message("Discord 没有运行", "Discord is not running"))
}

/// Collapses whitespace and fits Discord's length limits.
fn line(value: &str) -> Option<String> {
    let text = value.split_whitespace().collect::<Vec<_>>().join(" ");
    let text: String = text.chars().take(MAX_LINE_CHARS).collect();
    (text.chars().count() >= 2).then_some(text)
}

fn text<'a>(payload: &'a Value, path: &[&str]) -> &'a str {
    path.iter()
        .fold(payload, |value, key| &value[*key])
        .as_str()
        .unwrap_or_default()
}

/// Details: the app. State: the window title, or the song when titles are hidden.
fn activity(payload: &Value, show_title: bool) -> Value {
    let details =
        line(text(payload, &["process_name"])).unwrap_or_else(|| FALLBACK_DETAILS.to_string());
    let song = match (
        text(payload, &["metadata", "media", "title"]),
        text(payload, &["metadata", "media", "singer"]),
    ) {
        ("", _) => String::new(),
        (title, "") => title.to_string(),
        (title, singer) => format!("{title} - {singer}"),
    };
    let state = if show_title {
        line(text(payload, &["process_title"])).or_else(|| line(&song))
    } else {
        line(&song)
    };
    match state {
        Some(state) => json!({ "details": details, "state": state }),
        None => json!({ "details": details }),
    }
}

fn now_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis())
        .unwrap_or_default()
}

#[plugin_fn]
pub fn after_action(Json(event): Json<Value>) -> FnResult<Json<Value>> {
    if event["action"] != "report_activity" || event["ok"] != true {
        return Ok(Json(Value::Null));
    }
    let client_id = config::get("application_id")?.unwrap_or_default();
    let client_id = client_id.trim();
    if client_id.is_empty() {
        return Err(message(
            "请在插件设置里填写 Discord Application ID",
            "Set the Discord Application ID in the plugin settings",
        )
        .into());
    }
    let show_title = config::get("show_title")?.as_deref() == Some("true");
    let pid: u32 = config::get("waken.pid")?.unwrap_or_default().parse()?;

    let mut slot = SESSION.lock().unwrap();
    if slot
        .as_ref()
        .is_some_and(|session| session.client_id != client_id)
    {
        let old = slot.take().expect("session checked above");
        bridge(waken_ipc_close, json!({ "handle": old.handle }))?;
    }
    if slot.is_none() {
        *slot = Some(connect(client_id)?);
    }
    let session = slot.as_mut().expect("session connected above");

    let mut activity = activity(&event["payload"], show_title);
    let shown = activity.to_string();
    if shown != session.shown {
        session.shown = shown;
        session.started_at = now_millis();
    }
    activity["timestamps"] = json!({ "start": session.started_at });
    session.nonce += 1;
    let command = json!({
        "cmd": "SET_ACTIVITY",
        "args": { "pid": pid, "activity": activity },
        "nonce": session.nonce.to_string(),
    });
    let handle = session.handle;
    if let Err(error) = send(handle, OP_FRAME, &command).and_then(|()| receive(handle).map(drop)) {
        // The pipe breaks when Discord restarts; connect again on the next report.
        *slot = None;
        return Err(error.into());
    }
    Ok(Json(Value::Null))
}
