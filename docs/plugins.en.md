<div align="right">
  <span>[<a href="./plugins.en.md">English</a>]</span>
  <span>[<a href="./plugins.md">简体中文</a>]</span>
</div>

# Plugins

The desktop client (Windows / macOS / Linux) runs WASM plugins on [Extism](https://extism.org). Plugins run in a sandbox and can only use the permissions declared in `plugin.yaml` and approved by you.

Changes in the plugin folder reload automatically (hot reload), without restarting the client.

## Turning plugins on and installing

1. Turn on **Plugins** under **Settings → Extensions** and save. While the master switch is off, installed plugins do not run.
2. Pick an install source:
   - **Local file**: a `.zip` package or a single `.wasm` file
   - **URL**: the client downloads the package and shows its permissions first
   - **Plugin folder**: click **Open plugin folder** and drop the plugin folder in
3. The first two show a permission review before anything is installed; the plugin is installed and enabled once you confirm. Plugins dropped into the folder stay off until you turn them on in the list and confirm their permissions.
4. If an update asks for different permissions, the plugin turns off and the list shows **Permissions changed**. It runs again only after you turn it on and confirm.

Plugin folder location:

| Platform | Path |
| --- | --- |
| Windows | `%APPDATA%\com.waken-wa-reporter-rustc.app\plugins` |
| macOS | `~/Library/Application Support/com.waken-wa-reporter-rustc.app/plugins` |
| Linux | `~/.local/share/com.waken-wa-reporter-rustc.app/plugins` |

Each plugin has its own folder, `plugins/<id>/`. Folders starting with `.` are ignored.

## Permissions

Permissions are derived from `plugin.yaml` and listed before install and before enabling. The first three are highlighted in red, because they let data leave the device or touch files.

| Permission | Required when | Allows |
| --- | --- | --- |
| Network access | `allowed_hosts` is set | HTTP requests to those hosts through Extism |
| File access | `allowed_paths` is set | Reading and writing the mapped folders |
| Reads reports | `after_action` is exported | Receiving the full content and result of every action, e.g. for a webhook |
| Changes reports | Any other hook is exported | Rewriting, blocking, or taking over what gets reported and published |

After you confirm, the client writes `approval.json` into the plugin folder with the approved permissions. Deleting it disables the plugin.

## Package

```text
report-webhook.zip
├── plugin.yaml
└── plugin.wasm
```

### plugin.yaml

```yaml
id: report-webhook
name: Report webhook
version: 1.0.0
description: Forwards every accepted report to a webhook.
entry: plugin.wasm
hooks:
  - after_action
allowed_hosts:
  - hooks.example.com
config:
  webhook_url: https://hooks.example.com/waken
```

| Field | Required | Meaning |
| --- | --- | --- |
| `id` | Yes | Plugin ID and folder name; letters, digits, `-` and `_` only |
| `name` | Yes | Display name |
| `version` | Yes | Version |
| `description` | No | Shown in the `?` next to the plugin name |
| `entry` | Yes | The `.wasm` file, relative to the plugin folder |
| `hooks` | Yes | Hooks the plugin implements, see below |
| `interval_ms` | No | How often `provide` runs, default 10000 |
| `allowed_hosts` | No | Hosts the plugin may call; `*.example.com` works |
| `allowed_paths` | No | Folder mapping: `host folder: path inside the plugin` |
| `config` | No | String key-values, read through the Extism config API |

Unknown fields make the plugin fail to load; the error shows in the plugin list.

### Single .wasm

Installing a bare `.wasm` generates the manifest: `id` and `name` come from the file name (without extension), `version` is `0.0.0`, and `hooks` are detected from the exported functions. This form cannot declare network or file access.

## Runtime rules

- Each hook is a function the plugin exports; input and output are JSON strings.
- Functions not listed in `hooks` are never called. Returning `null` means "no change".
- Plugins run one after another in alphabetical `id` order.
- Each call has a 2-second limit and 16 MiB of memory.
- When a call fails (timeout, crash, output that is not JSON), the error shows in the plugin list and the current step stops:
  - A sample hook fails: this sample is not reported
  - `before_action` / `action_middle` fails: the action fails. Background sync logs a failed report; Manual and Inspiration show the error
  - `after_action` fails: only the error is recorded; the action result stands

## Hooks at a glance

| Hook | Kind | When |
| --- | --- | --- |
| `provide` | Sample | Every sample, throttled by `interval_ms` |
| `transform` | Sample | Every sample |
| `metadata` | Sample | Every sample |
| `before_action` | Action (beforeAction) | Before the action runs |
| `action_middle` | Action (ActionHandlerMiddle) | Before the built-in handler; can take over |
| `after_action` | Action (afterAction) | After the action finishes |

Full flow:

```text
capture the foreground app
  → provide → transform → metadata          (sample hooks, every sample)
  → dedupe: skip when nothing changed and no heartbeat is due
  → before_action → action_middle → send request → after_action   (action hooks)
```

Manual reports and inspirations have no sampling step and only go through the action hooks.

## Sample hooks

These run only during background sync and work on the captured foreground state.

### provide

Supplies a status, for example from a tool running locally.

- Input: `null`
- Output: `null`, or `{"process_name": "…", "process_title": "…"}` (either field may be omitted) to replace the current state
- Runs every `interval_ms`; the last result is reused in between

### transform

Rewrites or filters the sample.

Input:

```json
{
  "process_name": "WeChat.exe",
  "process_title": "Alice",
  "screen_locked": false,
  "screen_interactive": true
}
```

Output:

| Output | Effect |
| --- | --- |
| `null` | No change |
| `{"skip": true}` | Do not report this sample |
| `{"process_name": "…", "process_title": "…"}` | Rewrite; either field may be omitted |

Each plugin sees the sample as rewritten by the previous one.

### metadata

Adds fields to the report.

- Input: same as `transform` (after rewriting)
- Output: an object merged into the report's `metadata`; plugins merge in order and later ones win on the same key
- Added fields count for deduplication, so a change is reported right away

## Action hooks

These intercept client behaviors and follow the familiar beforeAction / ActionHandlerMiddle / afterAction pattern.

| `action` | Triggered when | `payload` |
| --- | --- | --- |
| `report_activity` | Background sync sends a report (heartbeats included) | The report body (the JSON sent to `POST /api/activity`) |
| `submit_activity` | You submit on the Manual page | Same as above |
| `publish_inspiration` | You publish an inspiration | The inspiration body (see below) |

Order:

1. `before_action`: every plugin in turn; may rewrite the payload or cancel the action
2. `action_middle`: the first plugin that returns `result` takes over; later plugins and the built-in handler are skipped
3. Built-in handler: sends the request (unless taken over)
4. `after_action`: every plugin receives the outcome

`report_activity` payload example:

```json
{
  "generatedHashKey": "9c1f4e7a2b6d8035e1a4c7f2b9d6e3a0",
  "process_name": "Code.exe",
  "process_title": "plugins.md - waken-wa-reporter",
  "device": "DESKTOP-WORK",
  "battery_level": 82,
  "is_charging": true,
  "device_type": "desktop",
  "push_mode": "realtime",
  "metadata": { "media": { "title": "Idol", "singer": "YOASOBI" } }
}
```

`publish_inspiration` payload fields: `title`, `content`, `contentLexical`, `imageDataUrl`, `generatedHashKey`, `attachCurrentStatus`, `preComputedStatusSnapshot`, `attachStatusDeviceHash`, `attachStatusActivityKey`, `attachStatusIncludeDeviceInfo`.

### before_action (beforeAction)

Input:

```json
{ "action": "report_activity", "payload": { … } }
```

Output:

| Output | Effect |
| --- | --- |
| `null` | No change |
| `{"payload": { … }}` | Replaces the payload. It must be a complete, valid payload, or the action fails |
| `{"cancel": true, "reason": "…"}` | Cancels the action. Background sync skips this report; Manual and Inspiration show `<plugin id>: <reason>` |

### action_middle (ActionHandlerMiddle)

Runs after every `before_action` and before the built-in handler, with the same input (the final payload).

| Output | Effect |
| --- | --- |
| `null` | Let the built-in handler run |
| `{"result": <any JSON>}` | The plugin handled the action; the built-in request is not sent |

When a plugin takes over, `result` becomes the action result: background sync treats the report as accepted and records `result` as the server response; Manual and Inspiration return `result` to the UI.

### after_action (afterAction)

Runs after the action finishes. Its output is ignored.

```json
{
  "action": "report_activity",
  "payload": { … },
  "ok": true,
  "result": { "success": true },
  "error": null
}
```

- `result`: the server's JSON response, or the raw text if it is not JSON; `null` on failure
- `error`: why it failed; for a device pending approval (HTTP 202), `ok` is `false` and `error` holds the message
- Actions cancelled by `before_action` do not trigger `after_action`

## Examples (Rust)

Written with [extism-pdk](https://crates.io/crates/extism-pdk) and compiled to `wasm32-unknown-unknown`:

```toml
[lib]
crate-type = ["cdylib"]

[dependencies]
extism-pdk = "1"
serde_json = "1"
```

```bash
rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown
# Rename target/wasm32-unknown-unknown/release/<name>.wasm to plugin.wasm and zip it with plugin.yaml
```

### Forward reports to a webhook

Uses the `plugin.yaml` above; permissions: Network access and Reads reports.

```rust
use extism_pdk::*;
use serde_json::Value;

#[plugin_fn]
pub fn after_action(Json(event): Json<Value>) -> FnResult<Json<Value>> {
    if event["ok"] == true {
        let url = config::get("webhook_url")?.expect("webhook_url is set in plugin.yaml");
        let request = HttpRequest::new(&url)
            .with_method("POST")
            .with_header("Content-Type", "application/json");
        http::request::<String>(&request, Some(event.to_string()))?;
    }
    Ok(Json(Value::Null))
}
```

### Hide chat names and stop reporting while a password manager is open

Set `hooks` to `transform` and `before_action`; permission: Changes reports.

```rust
use extism_pdk::*;
use serde_json::{json, Value};

#[plugin_fn]
pub fn transform(Json(sample): Json<Value>) -> FnResult<Json<Value>> {
    if sample["process_name"] == "WeChat.exe" {
        return Ok(Json(json!({ "process_title": "Chatting" })));
    }
    Ok(Json(Value::Null))
}

#[plugin_fn]
pub fn before_action(Json(event): Json<Value>) -> FnResult<Json<Value>> {
    if event["action"] == "report_activity" && event["payload"]["process_name"] == "KeePassXC.exe" {
        return Ok(Json(json!({ "cancel": true, "reason": "password manager" })));
    }
    Ok(Json(Value::Null))
}
```

Extism also has PDKs for Zig, Go, JavaScript, AssemblyScript, and more; export functions with the same names.
