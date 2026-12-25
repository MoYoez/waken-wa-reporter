<div align="right">
  <span>[<a href="./plugins.en.md">English</a>]</span>
  <span>[<a href="./plugins.md">简体中文</a>]</span>
</div>

# Plugins

The desktop client (Windows / macOS / Linux) and the Android client run WASM plugins on [Extism](https://extism.org). Plugins run in a sandbox and can only use the permissions declared in `plugin.yaml` and approved by you. Changes in the plugin folder reload automatically (hot reload), without restarting the client.

## Capability summary

| Area | Current capability | Entry point |
| --- | --- | --- |
| Sampling | Provide status, rewrite the app and window title, skip a report, and attach metadata | `provide`, `transform`, `metadata` |
| Forced rewrite | Keep native status rewriting independent of the foreground-app, window-title, and master plugin switches | `force_rewrite: true` |
| Actions | Rewrite, cancel, or take over background reports, manual reports, and inspiration publishing | `before_action`, `action_middle`, `after_action` |
| Client UI | CSS, UI scripts, overview extension points, and plugin settings slots | `ui.style`, `ui.script`, `formatActivity` |
| Local resources | Access declared hosts, folders, and local IPC channels | `allowed_hosts`, `allowed_paths`, `ipc` |
| Website cards | Display rows, native status rewriting, package CSS, shared styles, and device overrides | `metadata.plugins.<id>.display`, `site.card_css` |
| Communication | Exchange JSON or IPC data between WASM, UI scripts, and local programs | `on_message`, IPC Bridge |

Website style precedence starts with the package `plugin-default` shared style, followed by saved site shared styles and device-specific styles. Editing the package default in the admin creates a site override and keeps the package value intact.

Plugins can:

- **Process samples**: supply a status, rewrite or filter the foreground app, and add fields to reports
- **Intercept actions**: step in before and after automatic reports, manual reports, and published inspirations; rewrite, cancel, or take them over, or forward the outcome (webhooks)
- **Customize the interface**: override styles with CSS, and use a script to override display functions and mount their own UI in fixed places
- **Communicate**: exchange messages with their own UI script and with local programs (such as Discord) through the IPC Bridge

The official plugins live in [Waken-Wa/plugin-market](https://github.com/Waken-Wa/plugin-market) and are also the most complete examples:

| Plugin | Uses |
| --- | --- |
| [AI agent status](https://github.com/Waken-Wa/plugin-market/tree/main/ai-agent-status) | `provide`, `metadata`, `on_message`, folder mounts, UI script, IPC Bridge events |
| [Discord status](https://github.com/Waken-Wa/plugin-market/tree/main/discord-status) | `after_action`, local IPC, settings form |

---

## Using plugins

### Turning them on

Turn on **Plugins** in the **Extensions** sidebar tab and save. While the master switch is off, ordinary plugins do not run and their UI customizations are not loaded. An enabled plugin with `force_rewrite: true` can still run `provide` and `transform`.

### Installing

| Source | How |
| --- | --- |
| Drag and drop | Drag one or more `.zip` packages or `.wasm` files onto the **Extensions** view; permissions are reviewed one by one |
| Local files | Click the file button or drop zone and select one or more `.zip` / `.wasm` files |
| URL | Enter the plugin URL and click the download button |
| Plugin folder | Click **Open plugin folder** and drop the plugin folder in |

On Android, only **Local files** and **URL** are available.

The first three show a permission review first; each plugin is installed and enabled only after you confirm (batches can be reviewed one by one, skipped, or cancelled). Plugins dropped into the folder stay off until you turn them on in the list and confirm their permissions.

If an update asks for different permissions (hot reload included), the plugin turns off and shows **Permissions changed**. It runs again only after you turn it on and confirm.

### Settings

Settings declared in `plugin.yaml` become a form under **Plugin settings** below the plugin. Switches and choices save immediately; text and numbers save when you leave the field. The plugin then reloads with the new values.

### Plugin folder

| Platform | Path |
| --- | --- |
| Windows | `%APPDATA%\com.waken-wa-reporter-rustc.app\plugins` |
| macOS | `~/Library/Application Support/com.waken-wa-reporter-rustc.app/plugins` |
| Linux | `~/.local/share/com.waken-wa-reporter-rustc.app/plugins` |

Each plugin has its own folder, `plugins/<id>/`. Folders starting with `.` are ignored. Besides the plugin's own files, the client writes:

| File | Contents |
| --- | --- |
| `approval.json` | The permissions you approved; deleting it disables the plugin |
| `settings.json` | Values saved in the settings form; kept across updates |

---

## Permissions

Permissions are derived from `plugin.yaml` and listed before install and before enabling. The highlighted ones let data leave the device, touch files, or control the client.

| Permission | Required when | Allows | Highlighted |
| --- | --- | --- | --- |
| Network access | `allowed_hosts` is set | HTTP requests to those hosts through Extism | Yes |
| File access | `allowed_paths` is set | Reading and writing the mapped folders | Yes |
| Local programs | `ipc` is set | Connecting to those local channels through the IPC Bridge | Yes |
| App broadcasts | `broadcasts` is set | Receiving those Android app broadcasts and sending any declared snapshot requests | Yes |
| Runs UI scripts | `ui.script` is set | Running a script inside the client that can read and change everything in it, including your API token | Yes |
| Reads reports | `after_action` is exported | Receiving the full content and result of every action | Yes |
| Restyles the client | `ui.style` is set | Changing how the client looks | No |
| Changes reports | `provide`, `transform`, `metadata`, `before_action`, or `action_middle` is exported | Rewriting, blocking, or taking over what gets reported and published | No |

---

## Writing a plugin

### Package

```text
my-plugin.zip
├── plugin.yaml
├── plugin.wasm
└── ui/              optional
    ├── style.css
    └── script.js
```

`plugin.yaml` must be at the root of the archive. Installing a bare `.wasm` generates the manifest from its exported functions: `id` and name come from the file name, version is `0.0.0`, and it cannot declare network, file, local IPC, or UI files.

### plugin.yaml

```yaml
id: report-webhook
name:
  zh-CN: 上报 Webhook
  en-US: Report webhook
version: 1.0.0
platforms: [windows, macos, linux, android]
description:
  zh-CN: 把每次成功的上报转发到 Webhook。
  en-US: Forwards every accepted report to a webhook.
entry: plugin.wasm
hooks:
  - after_action
allowed_hosts:
  - hooks.example.com
settings:
  - key: webhook_url
    type: text
    label:
      zh-CN: Webhook 地址
      en-US: Webhook URL
    default: ""
```

| Field | Required | Meaning |
| --- | --- | --- |
| `id` | Yes | Plugin ID and folder name; letters, digits, `-` and `_` only |
| `name` | Yes | Display name: a string, or one per locale (`zh-CN`, `en-US`) |
| `version` | Yes | Version |
| `platforms` | To support Android | Platforms the plugin supports: `windows`, `macos`, `linux`, `android`. See **Declaring platforms** below |
| `force_rewrite` | No | With `true`, the enabled plugin's `provide` and `transform` hooks still run when the master plugin switch, foreground-app reporting, or window-title reporting is off. It forces native status rewriting only, not `metadata`, action hooks, or plugin UI. |
| `site` | No | The website card default style. `site.card_css` is sent with the plugin card when the site declares `pluginDisplay.css`, and the cloud site stores it as a shared style on first discovery. |
| `description` | No | Shown in the `?` next to the name; may be per locale |
| `entry` | Yes | The `.wasm` file, relative to the plugin folder |
| `hooks` | Yes | Hooks the plugin implements, see below |
| `interval_ms` | No | How often `provide` runs, default 10000 |
| `allowed_hosts` | No | Hosts the plugin may call; `*.example.com` works |
| `allowed_paths` | No | Folder mapping: `host folder: path inside the plugin`; host folders accept placeholders |
| `ipc` | No | Local channels the plugin may open; `discord-ipc-*` matches a prefix |
| `broadcasts` | No | Android app broadcasts to subscribe to, mounted at `/broadcasts/<action>`. See **Android broadcasts** below |
| `settings` | No | The settings form |
| `ui` | No | UI files: `style` (CSS) and `script` (ES module) |
| `config` | No | Fixed string key-values, read through the Extism config API |

Unknown fields make the plugin fail to load; the error shows in the plugin list.

#### Declaring platforms

The client checks `platforms` when a plugin is installed, loaded, and enabled. If the current platform is not listed, the plugin is not installed or run, and an error is shown.

- Leaving `platforms` out means `[windows, macos, linux]`, so existing desktop plugins need no change.
- To run on Android, a plugin must list `android`. A bare `.wasm` has no manifest and cannot declare platforms, so it installs on the desktop only.
- Clients up to v1.0.2 do not know this field and refuse to load plugins that contain `platforms`.

#### Differences on Android

- `process_name` is the package name, such as `com.tencent.mm`; `process_title` is the window title, or the app name when no title is available.
- Each plugin is loaded twice, in two processes: the background process runs the sampling hooks and `report_activity`; the UI process runs `submit_activity`, `publish_inspiration`, and `on_message`. The two copies do not share globals.
- `waken_emit` returns an `error` in the background process, which has no UI.
- There is no home folder, so `allowed_paths` starting with `~` are not mounted, and there are no local IPC channels of desktop programs such as Discord.

#### Android broadcasts (`broadcasts`)

Android plugins can declare external app broadcasts in `plugin.yaml`. The background reporter process registers the receiver, persists each envelope into an isolated folder mounted at `/broadcasts/<action>`, invalidates that plugin's `provide` cache, and wakes the sampling loop:

```yaml
broadcasts:
  - action: com.bandport.health.ACTION_STATE_EVENT
    request_action: com.bandport.health.ACTION_REQUEST_STATE
    request_package: com.bandport.health
    key_extra: event_type
```

| Field | Required | Meaning |
| --- | --- | --- |
| `action` | Yes | Android Intent action to listen for |
| `request_action` | No | Optional one-shot snapshot request broadcast sent when subscribing (must be paired with `request_package`) |
| `request_package` | When `request_action` is set | Target package for the explicit request broadcast (Android 8+ compatible) |
| `key_extra` | No | String extra key used to keep the latest payload per sub-event under `by_type/<value>.json`; defaults to `event_type` |

Inside the plugin, read `/broadcasts/<action>/latest.json` or `/broadcasts/<action>/by_type/<value>.json` using standard file APIs. Each file has the shape:

```json
{
  "action": "com.bandport.health.ACTION_STATE_EVENT",
  "received_at": 1766550000123,
  "extras": {
    "event_type": "device_status",
    "payload_json": "{...}"
  }
}
```

#### settings

| Field | Required | Meaning |
| --- | --- | --- |
| `key` | Yes | Config key; the plugin reads it with `config::get(key)` |
| `type` | Yes | `text`, `number`, `toggle`, or `select` |
| `label` | Yes | Name, per locale |
| `help` | No | Shown in the `?`, per locale |
| `default` | Yes | Default value, matching `type` |
| `options` | For `select` | `- { value: …, label: { zh-CN: …, en-US: … } }` |

The plugin always reads strings: toggles are `"true"` / `"false"`, numbers are their decimal form. **Extism passes an empty string as a missing value**, so treat "missing" as empty for text settings, e.g. `config::get(key)?.unwrap_or_default()` in Rust.

#### allowed_paths placeholders

| Form | Meaning |
| --- | --- |
| `~/.codex` | A path under the home folder |
| `${CODEX_HOME:-~/.codex}` | The `CODEX_HOME` environment variable, or the fallback after `:-` |
| `{setting:whale_data_dir}` | The value of one of the plugin's own settings; changing it remounts without re-approval |

Folders that do not exist on the machine, unset variables without a fallback, and empty settings are **not mounted**; the plugin finds nothing at that path. The review dialog shows where each entry points.

#### Config added by the client

| Key | Value |
| --- | --- |
| `waken.locale` | Client language, `zh-CN` or `en-US`, for localizing plugin output |
| `waken.utc_offset_minutes` | The local UTC offset in minutes (WASI has no time zone data; use it to bucket by local day) |
| `waken.pid` | The client's process ID (some local RPC protocols need it, such as Discord's) |

When a setting and a `config` key share a name, the setting wins.

### Runtime rules

- Each hook is a function the plugin exports; input and output are JSON strings. Functions not listed in `hooks` are never called; returning `null` means "no change".
- Plugins run one after another in alphabetical `id` order.
- Each call has a **2-second** limit and **16 MiB** of memory. Read large files in batches: keep your progress in plugin memory and continue on the next call (see the AI agent status plugin).
- A plugin instance lives as long as the plugin is loaded, so globals survive between calls; a reload (hot reload, settings change, re-enable) starts fresh.
- While foreground-app or window-title reporting is off, only plugins with `force_rewrite: true` see the real value; other plugins see an empty string. A field no plugin rewrites is not reported.
- `force_rewrite: true` makes only `provide` and `transform` independent of the reporting switches. It does not run other hooks and does not run a plugin that is disabled or unapproved.
- When a call fails (timeout, crash, output that is not JSON), the error shows in the plugin list and the current step stops:
  - A sample hook fails: this sample is not reported
  - `before_action` / `action_middle` fails: the action fails. Background sync logs a failed report; Manual and Inspiration show the error
  - `after_action` fails: only the error is recorded; the action result stands

### Hooks at a glance

| Hook | Kind | When |
| --- | --- | --- |
| `provide` | Sample | Every sample, throttled by `interval_ms` |
| `transform` | Sample | Every sample |
| `metadata` | Sample | Every sample |
| `before_action` | Action (beforeAction) | Before the action runs |
| `action_middle` | Action (ActionHandlerMiddle) | Before the built-in handler; can take over |
| `after_action` | Action (afterAction) | After the action finishes |
| `on_message` | IPC Bridge | When the plugin's UI script sends a request |

```text
capture the foreground app
  → provide → transform → metadata                              sample hooks, every sample
  → dedupe: skip when nothing changed and no heartbeat is due
  → before_action → action_middle → send request → after_action   action hooks
```

Manual reports and inspirations have no sampling step and only go through the action hooks.

### Sample hooks

These run only during background sync and work on the captured foreground state. All three receive the same input:

```json
{
  "process_name": "WeChat.exe",
  "process_title": "Alice",
  "screen_locked": false,
  "screen_interactive": true,
  "do_not_disturb": false,
  "server": { "pluginNamespace": "plugins", "pluginDisplay": { "maxRows": 3, "…": "…" } }
}
```

`server` holds the capabilities the site declares in `/api/activity/verify`, read once when background sync starts. If that fails (no network, device awaiting approval) it is `null` until it is read again after the next accepted report. Older sites do not declare any, and it stays `null`. Plugins can use it to decide what to send; see "Showing up on the site" below.

| Hook | Output |
| --- | --- |
| `provide` | `null`, or `{"process_name": "…", "process_title": "…"}` (either may be omitted) to replace the current state. Runs every `interval_ms`; the last result is reused in between |
| `transform` | `null`; `{"skip": true}` to not report this sample; or `{"process_name": "…", "process_title": "…"}` to rewrite. Each plugin sees the result of the previous one. With `force_rewrite: true`, this native rewrite ignores the foreground-app and window-title reporting switches |
| `metadata` | An object merged into the report's `metadata`; later plugins win on the same key. Added fields count for deduplication, so a change is reported right away |

### Action hooks

| `action` | Triggered when | `payload` |
| --- | --- | --- |
| `report_activity` | Background sync sends a report (heartbeats included) | The report body (the JSON sent to `POST /api/activity`) |
| `submit_activity` | You submit on the Manual page | Same as above |
| `publish_inspiration` | You publish an inspiration | The inspiration body |

Order: every plugin's `before_action` in turn → the first plugin whose `action_middle` returns `result` takes over → otherwise the request is sent → every plugin's `after_action` receives the outcome.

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

#### before_action

Input: `{"action": "report_activity", "payload": { … }}`.

| Output | Effect |
| --- | --- |
| `null` | No change |
| `{"payload": { … }}` | Replaces the payload; it must be complete and valid, or the action fails |
| `{"cancel": true, "reason": "…"}` | Cancels. Background sync skips this report; Manual and Inspiration show `<plugin id>: <reason>` |

#### action_middle

Runs after every `before_action` and before the built-in handler, with the same input (the final payload).

| Output | Effect |
| --- | --- |
| `null` | Let the built-in handler run |
| `{"result": <any JSON>}` | The plugin handled it; no request is sent. Background sync treats the report as accepted and records `result` as the server response; Manual and Inspiration return `result` to the UI |

#### after_action

Its output is ignored.

```json
{
  "action": "report_activity",
  "payload": { … },
  "ok": true,
  "result": { "success": true },
  "error": null
}
```

`result` is the server's JSON response (raw text if it is not JSON, `null` on failure). For a device pending approval (HTTP 202), `ok` is `false` and `error` holds the message. Actions cancelled by `before_action` do not trigger `after_action`.

---

### Showing up on the site

A plugin writes its own data under `metadata.plugins.<plugin id>`, not at the top level of `metadata`. Its `display` holds the rows visitors may see:

```json
{
  "plugins": {
    "demo-weather": {
      "display": {
        "card": "weather",
        "rows": [{ "icon": "sun", "text": "Shanghai, sunny, 23°C", "detail": "Humidity 41%", "url": "https://…" }]
      },
      "temperature": 23
    }
  }
}
```

- At most 3 rows. `text` is required, `detail` and `url` are optional; the length limits and the Lucide icon names allowed are in `server.pluginDisplay`, and `url` must be https. Everything shows as plain text.
- `card` is an optional card name the site owner can target in CSS.
- Until the site owner registers the plugin on the Waken-Wa admin **Plugin cards** tab, visitors see nothing under `plugins`. Once registered, the rows show on the homepage status and the SVG status card, other fields can be made public one by one, and the owner can write CSS for this card alone.
- Send `display` only when `server.pluginDisplay` is present; older sites do not understand it. The AI agent status plugin does this: older sites get `aiAgent` only, newer ones also get the card.
- Native and card styles can be used together. `transform` rewrites the device's native status, while `metadata.plugins.<plugin id>.display` supplies card content. Card CSS also supports a top-level `:host { ... }` rule for restyling the whole homepage device card. Ordinary `.plugin-card-*` selectors stay on the plugin card itself.
- A plugin package can provide a default shared style in `plugin.yaml` under `site.card_css`. The site creates an immutable `plugin-default` shared variant when it first receives the style. Editing and saving it creates a site override, while device-specific variants take precedence and the original package default stays intact.
- The site admin can set a display priority for each plugin card. Lower numbers appear first, ties use stable plugin id order, and older registrations use `100`.

The plugin card editor looks like this:

![Plugin card editor](assets/plugin-card-editor.png)

The preview supports both card-style rows and native-looking rows:

![Plugin card preview](assets/plugin-card-preview.png)

![Native status row preview](assets/plugin-card-native-row.png)

## Customizing the interface

UI files load only while the plugin is enabled and the saved master switch is on, and they reload whenever the plugin folder changes.

### Styles (CSS overrides)

`ui.style` **must be a file path relative to the plugin folder** (e.g. `ui/style.css`; never paste inline CSS into `plugin.yaml`). The stylesheet is loaded after the client's own styles; prefer overriding fixed CSS variables (see [`plugin-market/GUIDE_EN.md`](https://github.com/Waken-Wa/plugin-market/blob/main/GUIDE_EN.md) for the full pinned variable list):

```css
:root {
  --accent: #7c3aed;        /* accent color */
  --accent-faint: #ede9fe;  /* soft accent container */
  --body: #fffdf8;          /* main surface and elevated field fill */
  --surface-group: #f7f4ec; /* grouped card surface */
  --well: #f4f1ea;          /* window frame and sidebar surface */
  --radius-panel: 20px;     /* main surface corner */
  --radius-group: 14px;     /* card group corner */
  --radius-field: 10px;     /* input field corner */
}
```

Do not reference web-site variables (`--foreground` / `--background`) inside client themes. Class names may change between client versions; pin a client version when restyling specific elements.

### UI script

`ui.script` is an ES module run inside the client. Its default export receives the plugin API; the function it returns runs on reload, for cleanup:

```js
export default function setup(waken) {
  const stop = waken.bridge.on("preview", (params) => console.log(params));
  return () => stop();
}
```

| API | Meaning |
| --- | --- |
| `waken.id` | Plugin ID |
| `waken.locale` | Current language, `zh-CN` or `en-US` |
| `waken.settings` | Current values of the settings form |
| `waken.t(text)` | Picks the current language from `{ "zh-CN": …, "en-US": … }` |
| `waken.override(name, fn)` | Overrides an extension point |
| `waken.mount(slot, render)` | Mounts UI into a slot; `render(element)` may return a cleanup function |
| `waken.bridge.call(method, params)` | Calls the plugin's `on_message` and resolves with `result`; throws on error |
| `waken.bridge.on(method, handler)` | Receives events the plugin sends with `waken_emit`; returns an unsubscribe function |

#### Extension points

| Name | Signature | Purpose |
| --- | --- | --- |
| `formatActivity` | `(activity, view) => view` | How the current activity shows on Overview. `activity` is `{ processName, processTitle, media, metadata }`; `view` is `{ title, subtitle }` as left by the previous plugin |

```js
export default function setup(waken) {
  waken.override("formatActivity", (activity, view) =>
    activity.processName === "Code.exe" ? { ...view, title: "Coding" } : view,
  );
}
```

#### Slots

| Name | Where |
| --- | --- |
| `overview` | Below the current activity on Overview |
| `plugin-settings` | At the end of this plugin's **Plugin settings** |

Slots can use the client's class names (such as `setting-row` and `setting-copy`) to match native settings rows.

---

## IPC Bridge

Plugins, UI scripts, and local programs all talk in JSON messages, in the classic request / response shape:

| Message | Shape |
| --- | --- |
| Request | `{"id": 1, "method": "preview", "params": …}` |
| Success | `{"result": …}` |
| Failure | `{"error": {"message": "…"}}` |
| Event | `{"method": "preview", "params": …}` |

### UI script ↔ plugin

- **UI → plugin**: `waken.bridge.call(method, params)` hands the request to the plugin's exported `on_message` (declare it in `hooks`), which returns a response.
- **Plugin → UI**: the plugin calls the host function `waken_emit({"method", "params"})`, and the UI receives it with `waken.bridge.on(method)`.

```rust
#[plugin_fn]
pub fn on_message(Json(message): Json<Value>) -> FnResult<Json<Value>> {
    Ok(Json(match message["method"].as_str() {
        Some("ping") => json!({ "result": "pong" }),
        _ => json!({ "error": { "message": "unknown method" } }),
    }))
}
```

### Plugin ↔ local programs

A plugin can connect to the local channels declared in `ipc` (Windows named pipes `\\.\pipe\<name>`; on macOS / Linux, a socket of that name in `XDG_RUNTIME_DIR`, `TMPDIR`, `TMP`, `TEMP`, or `/tmp`). Data is raw bytes passed as base64; the plugin implements the protocol.

### Host functions

All host functions live in Extism's `extism:host/user` namespace, take one JSON string, and return `{"result": …}` or `{"error": {"message": …}}`:

| Function | Input | Result |
| --- | --- | --- |
| `waken_emit` | `{"method", "params"}` | `null`; the event goes to this plugin's UI script |
| `waken_ipc_open` | `{"endpoint": "discord-ipc-0"}` | A connection handle (number); the endpoint must be declared in `ipc` |
| `waken_ipc_write` | `{"handle", "data": "<base64>"}` | `null` |
| `waken_ipc_read` | `{"handle", "timeout_ms": 500}` | The data read (base64), or `null` on timeout; `timeout_ms` is at most 1000 |
| `waken_ipc_close` | `{"handle"}` | `null` |

Connections a plugin opened close automatically when it is disabled, uninstalled, or reloaded.

```rust
#[host_fn]
extern "ExtismHost" {
    fn waken_emit(input: String) -> String;
    fn waken_ipc_open(input: String) -> String;
    fn waken_ipc_write(input: String) -> String;
    fn waken_ipc_read(input: String) -> String;
    fn waken_ipc_close(input: String) -> String;
}
```

---

## Building

In Rust, depend on [extism-pdk](https://crates.io/crates/extism-pdk) and **pin exact crate versions** (matching [`plugin-market/GUIDE_EN.md`](https://github.com/Waken-Wa/plugin-market/blob/main/GUIDE_EN.md)):

```toml
[lib]
crate-type = ["cdylib"]

[dependencies]
extism-pdk = "=1.4.1"
serde = { version = "=1.0.230", features = ["derive"] }
serde_json = "=1.0.157"
```

```bash
rustup target add wasm32-wasip1
cargo build --release --locked --target wasm32-wasip1
```

Plugins that read files (`allowed_paths`) must target `wasm32-wasip1`; others may also use `wasm32-unknown-unknown`. Rename the output to `plugin.wasm` and zip it with `plugin.yaml` and `ui/`. The official plugins' packaging script is [`plugin-market/package.sh`](https://github.com/Waken-Wa/plugin-market/blob/main/package.sh).

Extism also has PDKs for Zig, Go, JavaScript, AssemblyScript, and more; export functions with the same names.

## Examples

### Forward reports to a webhook

Uses the `plugin.yaml` above.

```rust
use extism_pdk::*;
use serde_json::Value;

#[plugin_fn]
pub fn after_action(Json(event): Json<Value>) -> FnResult<Json<Value>> {
    let url = config::get("webhook_url")?.unwrap_or_default();
    if event["ok"] == true && !url.is_empty() {
        let request = HttpRequest::new(&url)
            .with_method("POST")
            .with_header("Content-Type", "application/json");
        http::request::<String>(&request, Some(event.to_string()))?;
    }
    Ok(Json(Value::Null))
}
```

### Hide chat names and stop reporting while a password manager is open

Set `hooks` to `transform` and `before_action`.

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

### Only change the accent color

With no hooks, set `hooks` to `[]`, point `entry` at a `.wasm` that exports nothing in particular, and `ui.style` at the stylesheet:

```css
:root {
  --accent: #db2777;
}
```
