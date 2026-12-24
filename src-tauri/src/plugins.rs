//! WASM plugins (Extism) that extend the reporter.
//!
//! Each plugin lives in `<app data>/plugins/<id>/` with a `plugin.yaml`
//! manifest, its `.wasm` entry, and optional UI files. The directory is
//! watched: adding, replacing, or removing files reloads every plugin.
//!
//! A plugin only runs after the user approves its permissions in Settings.
//! The approval is stored next to the plugin; when a reload brings different
//! permissions, the plugin stays off until the user approves it again.
//!
//! Hooks are functions the plugin exports, JSON in and JSON out:
//! - sample hooks run on every sampling tick: `provide`, `transform`, `metadata`
//! - action hooks run around each action: `before_action`, `action_middle`, `after_action`
//! - `on_message` answers requests from the plugin's UI script (IPC Bridge)
//!
//! A manifest declares the `platforms` it supports; the host refuses to install or
//! load it anywhere else. On Android two processes each run a host over the same
//! folder: the client UI, and the background reporter that samples.
//!
//! `docs/plugins.md` documents every payload.

use std::collections::{BTreeMap, HashSet};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant};

use extism::{Function, Manifest, Plugin, PluginBuilder, Wasm};
use notify::{EventKindMask, RecommendedWatcher, RecursiveMode, Watcher};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use tauri::{AppHandle, Emitter, Manager};

use crate::backend_locale::{load_locale, BackendLocale};
use crate::platform::ForegroundSnapshot;
use crate::plugin_bridge;
use crate::state_store::atomic_write;

const MANIFEST_FILE: &str = "plugin.yaml";
const WASM_FILE: &str = "plugin.wasm";
/// Written when the user approves a plugin; holds the approved permissions.
const APPROVAL_FILE: &str = "approval.json";
/// Values the user entered in the plugin's settings form.
const SETTINGS_FILE: &str = "settings.json";
const STAGING_PREFIX: &str = ".staging-";
/// Tells Wasmtime where to keep compiled plugins; written when the host starts.
const CACHE_CONFIG_FILE: &str = "plugin-cache.toml";
const CACHE_DIR: &str = "plugins";
const BROADCASTS_DIR: &str = "broadcasts";
const MAX_BROADCAST_ACTION_LEN: usize = 128;
const MAX_BROADCAST_KEY_EXTRA_LEN: usize = 64;
pub(crate) const CHANGED_EVENT: &str = "plugins-changed";
/// Config key the host adds so plugins can localize their output.
const LOCALE_CONFIG_KEY: &str = "waken.locale";
/// Config key with the local UTC offset; WASI has no time zone database.
const UTC_OFFSET_CONFIG_KEY: &str = "waken.utc_offset_minutes";
/// Config key with the client's process ID, which some local RPC protocols require.
const PID_CONFIG_KEY: &str = "waken.pid";
const CALL_TIMEOUT: Duration = Duration::from_secs(2);
/// 16 MiB of linear memory (64 KiB pages).
const MEMORY_MAX_PAGES: u32 = 256;
const DEFAULT_PROVIDE_INTERVAL_MS: u64 = 10_000;
const RELOAD_DEBOUNCE: Duration = Duration::from_millis(300);
const SITE_CARD_CSS_MAX_LENGTH: usize = 8_000;
#[cfg(desktop)]
const MAX_DROPPED_PLUGIN_BYTES: u64 = 64 * 1024 * 1024;

#[cfg(desktop)]
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DroppedPluginFile {
    pub file_name: String,
    pub bytes: Vec<u8>,
}

#[cfg(desktop)]
static DROPPED_PLUGIN_FILES: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();

#[cfg(desktop)]
fn dropped_files() -> &'static Mutex<HashSet<PathBuf>> {
    DROPPED_PLUGIN_FILES.get_or_init(|| Mutex::new(HashSet::new()))
}

#[cfg(desktop)]
fn is_supported_plugin_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("zip") || ext.eq_ignore_ascii_case("wasm"))
}

/// Records file paths from a native OS drag-and-drop onto the main window so the
/// frontend can read only user-dropped `.zip` / `.wasm` plugin packages.
#[cfg(desktop)]
pub fn register_dropped_paths(paths: &[PathBuf]) {
    let mut allowed = dropped_files()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    allowed.clear();
    for path in paths {
        if is_supported_plugin_path(path) && path.is_file() {
            allowed.insert(path.clone());
        }
    }
}

/// Reads and consumes a `.zip` or `.wasm` plugin file previously dropped onto the window.
#[cfg(desktop)]
pub fn read_dropped_file(raw_path: &str) -> Result<DroppedPluginFile, String> {
    let path = PathBuf::from(raw_path);
    let was_dropped = {
        let mut allowed = dropped_files()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        allowed.remove(&path)
    };
    if !was_dropped {
        return Err(format!("dropped plugin path is not authorized: {raw_path}"));
    }
    if !is_supported_plugin_path(&path) {
        return Err(format!("unsupported plugin file: {raw_path}"));
    }
    let metadata = std::fs::metadata(&path).map_err(|error| error.to_string())?;
    if !metadata.is_file() {
        return Err(format!("plugin path is not a file: {raw_path}"));
    }
    if metadata.len() > MAX_DROPPED_PLUGIN_BYTES {
        return Err(format!(
            "plugin file exceeds {} MiB limit",
            MAX_DROPPED_PLUGIN_BYTES / (1024 * 1024)
        ));
    }
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .filter(|name| !name.is_empty())
        .ok_or_else(|| format!("invalid plugin file name: {raw_path}"))?;
    let bytes = std::fs::read(&path).map_err(|error| error.to_string())?;
    Ok(DroppedPluginFile { file_name, bytes })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Hook {
    Provide,
    Transform,
    Metadata,
    BeforeAction,
    ActionMiddle,
    AfterAction,
    OnMessage,
}

impl Hook {
    const ALL: [Hook; 7] = [
        Hook::Provide,
        Hook::Transform,
        Hook::Metadata,
        Hook::BeforeAction,
        Hook::ActionMiddle,
        Hook::AfterAction,
        Hook::OnMessage,
    ];

    /// Name of the function the plugin exports for this hook.
    fn export(self) -> &'static str {
        match self {
            Hook::Provide => "provide",
            Hook::Transform => "transform",
            Hook::Metadata => "metadata",
            Hook::BeforeAction => "before_action",
            Hook::ActionMiddle => "action_middle",
            Hook::AfterAction => "after_action",
            Hook::OnMessage => "on_message",
        }
    }
}

/// Client behaviors that action hooks intercept.
#[derive(Clone, Copy, Debug)]
pub enum Action {
    /// Background sync sends an activity report (heartbeats included).
    ReportActivity,
    /// The user submits an activity from the Manual page.
    SubmitActivity,
    /// The user publishes an inspiration entry.
    PublishInspiration,
}

impl Action {
    fn name(self) -> &'static str {
        match self {
            Action::ReportActivity => "report_activity",
            Action::SubmitActivity => "submit_activity",
            Action::PublishInspiration => "publish_inspiration",
        }
    }
}

/// Systems a plugin can declare in `platforms`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Platform {
    Windows,
    Macos,
    Linux,
    Android,
}

impl Platform {
    #[cfg(target_os = "windows")]
    const CURRENT: Self = Self::Windows;
    #[cfg(target_os = "macos")]
    const CURRENT: Self = Self::Macos;
    #[cfg(target_os = "linux")]
    const CURRENT: Self = Self::Linux;
    #[cfg(target_os = "android")]
    const CURRENT: Self = Self::Android;

    /// Plugins written before `platforms` existed only ever ran on the desktop.
    fn desktop() -> Vec<Self> {
        vec![Self::Windows, Self::Macos, Self::Linux]
    }

    fn name(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::Macos => "macOS",
            Self::Linux => "Linux",
            Self::Android => "Android",
        }
    }
}

/// A plain string, or one text per locale (`zh-CN: …`, `en-US: …`).
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Text {
    Plain(String),
    Localized(BTreeMap<String, String>),
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PluginManifest {
    pub id: String,
    pub name: Text,
    pub version: String,
    /// Where the plugin runs. Android has to be declared.
    #[serde(default = "Platform::desktop")]
    pub platforms: Vec<Platform>,
    /// Runs `provide` and `transform` even when the global plugin switch or
    /// foreground/title reporting switches are off.
    #[serde(default)]
    pub force_rewrite: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub site: Option<PluginSiteSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<Text>,
    pub entry: String,
    pub hooks: Vec<Hook>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interval_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed_hosts: Vec<String>,
    /// Host directory -> path seen by the plugin. Grants file access.
    /// Host directories accept `{setting:key}`, `${VAR:-fallback}`, and `~`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub allowed_paths: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub config: BTreeMap<String, String>,
    /// Settings shown as a form in the client; values reach the plugin as config.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settings: Vec<SettingSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui: Option<UiSpec>,
    /// Local endpoints the plugin may open through the IPC Bridge, e.g. `discord-ipc-*`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ipc: Vec<String>,
    /// Android broadcasts the plugin subscribes to, mounted under `/broadcasts/<action>`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub broadcasts: Vec<BroadcastSpec>,
}

/// An Android broadcast a plugin subscribes to, with an optional explicit snapshot
/// request sent when the background listener starts.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BroadcastSpec {
    /// Intent action to listen for, e.g. `com.bandport.health.ACTION_STATE_EVENT`.
    pub action: String,
    /// Optional explicit request action sent when subscribing, e.g.
    /// `com.bandport.health.ACTION_REQUEST_STATE`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_action: Option<String>,
    /// Target package for `request_action` (required whenever `request_action` is set).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_package: Option<String>,
    /// Optional string extra key used to store the latest payload per sub-event type
    /// under `/broadcasts/<action>/by_type/<value>.json`. Defaults to `event_type`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_extra: Option<String>,
}

/// Frontend view of a `BroadcastSpec` (camelCase for TypeScript).
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BroadcastInfo {
    pub action: String,
    pub request_action: Option<String>,
    pub request_package: Option<String>,
    pub key_extra: Option<String>,
}

impl From<&BroadcastSpec> for BroadcastInfo {
    fn from(spec: &BroadcastSpec) -> Self {
        Self {
            action: spec.action.clone(),
            request_action: spec.request_action.clone(),
            request_package: spec.request_package.clone(),
            key_extra: spec.key_extra.clone(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PluginSiteSpec {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_css: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SettingKind {
    Text,
    Number,
    Toggle,
    Select,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SettingSpec {
    pub key: String,
    #[serde(rename = "type")]
    pub kind: SettingKind,
    /// Display name per locale, e.g. `zh-CN: …` and `en-US: …`.
    pub label: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub help: BTreeMap<String, String>,
    pub default: Value,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<SettingOption>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SettingOption {
    pub value: String,
    pub label: BTreeMap<String, String>,
}

/// UI files, relative to the plugin folder.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct UiSpec {
    /// Stylesheet added to the client after its own styles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    /// ES module run inside the client; its default export receives the plugin API.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub script: Option<String>,
}

/// Sensitive capabilities derived from a manifest, shown before install and enable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    /// Can send HTTP requests to `allowed_hosts`.
    Network,
    /// Can read and write `allowed_paths`.
    Filesystem,
    /// Can talk to local programs through the `ipc` endpoints.
    LocalIpc,
    /// Can receive Android broadcasts declared in `broadcasts` and send declared requests.
    Broadcast,
    /// Runs a script inside the client with full access to it.
    UiScript,
    /// Receives every action and its result (`after_action`), e.g. to forward it as a webhook.
    ReportAccess,
    /// Restyles the client.
    UiStyle,
    /// Can rewrite, replace, block, or take over what the client reports and publishes.
    ActivityControl,
}

impl PluginManifest {
    pub fn permissions(&self) -> Vec<Permission> {
        let mut permissions = Vec::new();
        if !self.allowed_hosts.is_empty() {
            permissions.push(Permission::Network);
        }
        if !self.allowed_paths.is_empty() {
            permissions.push(Permission::Filesystem);
        }
        if !self.ipc.is_empty() {
            permissions.push(Permission::LocalIpc);
        }
        if !self.broadcasts.is_empty() {
            permissions.push(Permission::Broadcast);
        }
        if self.ui.as_ref().is_some_and(|ui| ui.script.is_some()) {
            permissions.push(Permission::UiScript);
        }
        if self.hooks.contains(&Hook::AfterAction) {
            permissions.push(Permission::ReportAccess);
        }
        if self.ui.as_ref().is_some_and(|ui| ui.style.is_some()) {
            permissions.push(Permission::UiStyle);
        }
        if self.hooks.iter().any(|hook| {
            matches!(
                hook,
                Hook::Provide
                    | Hook::Transform
                    | Hook::Metadata
                    | Hook::BeforeAction
                    | Hook::ActionMiddle
            )
        }) {
            permissions.push(Permission::ActivityControl);
        }
        permissions
    }
}

/// An `allowed_paths` entry as written, where it points on this machine, and
/// the path the plugin sees.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PathMount {
    pub host: String,
    pub expanded: Option<String>,
    pub guest: String,
}

/// What the user approved. A plugin runs only while this matches its manifest.
#[derive(Debug, PartialEq, Eq, Deserialize, Serialize)]
struct Approval {
    permissions: Vec<Permission>,
    allowed_hosts: Vec<String>,
    allowed_paths: BTreeMap<String, String>,
    ipc: Vec<String>,
    #[serde(default)]
    broadcasts: Vec<BroadcastSpec>,
}

impl Approval {
    fn of(manifest: &PluginManifest) -> Self {
        Self {
            permissions: manifest.permissions(),
            allowed_hosts: manifest.allowed_hosts.clone(),
            allowed_paths: manifest.allowed_paths.clone(),
            ipc: manifest.ipc.clone(),
            broadcasts: manifest.broadcasts.clone(),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginInfo {
    pub id: String,
    pub name: Text,
    pub version: String,
    pub force_rewrite: bool,
    pub site_css: bool,
    pub description: Option<Text>,
    pub hooks: Vec<Hook>,
    pub permissions: Vec<Permission>,
    pub allowed_hosts: Vec<String>,
    pub allowed_paths: Vec<PathMount>,
    pub ipc: Vec<String>,
    pub broadcasts: Vec<BroadcastInfo>,
    pub settings: Vec<SettingSpec>,
    pub values: Map<String, Value>,
    pub ui: Option<UiSpec>,
    pub enabled: bool,
    /// Approved before, but the manifest now asks for different permissions.
    pub permissions_changed: bool,
    pub error: Option<String>,
}

fn info(
    manifest: &PluginManifest,
    values: Map<String, Value>,
    enabled: bool,
    permissions_changed: bool,
    error: Option<String>,
) -> PluginInfo {
    PluginInfo {
        id: manifest.id.clone(),
        name: manifest.name.clone(),
        version: manifest.version.clone(),
        force_rewrite: manifest.force_rewrite,
        site_css: manifest
            .site
            .as_ref()
            .and_then(|site| site.card_css.as_deref())
            .is_some_and(|css| !css.trim().is_empty()),
        description: manifest.description.clone(),
        hooks: manifest.hooks.clone(),
        permissions: manifest.permissions(),
        allowed_hosts: manifest.allowed_hosts.clone(),
        allowed_paths: manifest
            .allowed_paths
            .iter()
            .map(|(host, guest)| PathMount {
                host: host.clone(),
                expanded: expand_path(host, &values),
                guest: guest.clone(),
            })
            .collect(),
        ipc: manifest.ipc.clone(),
        broadcasts: manifest
            .broadcasts
            .iter()
            .map(BroadcastInfo::from)
            .collect(),
        settings: manifest.settings.clone(),
        values,
        ui: manifest.ui.clone(),
        enabled,
        permissions_changed,
        error,
    }
}

struct LoadedPlugin {
    /// Actual folder on disk under `plugins/`; may differ from `manifest.id`
    /// when a user extracts a versioned archive such as `ai-agent-status-1.0.0`.
    dir: PathBuf,
    manifest: PluginManifest,
    values: Map<String, Value>,
    /// `None` until the current permissions are approved.
    instance: Option<Mutex<Plugin>>,
    permissions_changed: bool,
    provide_cache: Mutex<Option<ProvideCacheEntry>>,
}

struct ProvideCacheEntry {
    at: Instant,
    screen_locked: Option<bool>,
    screen_interactive: Option<bool>,
    do_not_disturb: Option<bool>,
    value: Option<Value>,
}

/// Sends an event to the client UI.
pub type EventSink = Arc<dyn Fn(&str, Value) -> Result<(), String> + Send + Sync>;

/// What the process that runs the host provides.
pub struct HostEnvironment {
    /// Holds the `plugins` folder.
    pub data_dir: PathBuf,
    /// Holds compiled plugins; the system may empty it.
    pub cache_dir: PathBuf,
    /// Read on every reload.
    pub locale: Box<dyn Fn() -> BackendLocale + Send + Sync>,
    pub events: EventSink,
}

pub struct PluginHost {
    data_dir: PathBuf,
    dir: PathBuf,
    cache_config: PathBuf,
    locale: Box<dyn Fn() -> BackendLocale + Send + Sync>,
    events: EventSink,
    plugins: RwLock<Vec<Arc<LoadedPlugin>>>,
    /// Load and call errors, keyed by plugin id (or folder name).
    errors: RwLock<BTreeMap<String, String>>,
    watcher: Mutex<Option<RecommendedWatcher>>,
}

static HOST: OnceLock<Arc<PluginHost>> = OnceLock::new();
/// The connected server's capabilities, passed to sampling hooks as `server`.
static SERVER_CAPABILITIES: RwLock<Option<Value>> = RwLock::new(None);

/// Set when the reporter connects; `None` until the server has answered, and for
/// servers that do not declare capabilities.
pub fn set_server_capabilities(capabilities: Option<Value>) {
    *SERVER_CAPABILITIES
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = capabilities;
}

/// Starts the host in the process that shows the client UI.
pub fn init_for_app(app: &AppHandle) -> Result<(), String> {
    let paths = app.path();
    let locale_app = app.clone();
    let events_app = app.clone();
    init(HostEnvironment {
        data_dir: paths.app_data_dir().map_err(|error| error.to_string())?,
        cache_dir: paths.app_cache_dir().map_err(|error| error.to_string())?,
        locale: Box::new(move || load_locale(&locale_app)),
        events: Arc::new(move |event, payload| {
            events_app
                .emit(event, payload)
                .map_err(|error| error.to_string())
        }),
    })
}

/// Points Wasmtime at an explicit cache folder. Its default needs a home folder,
/// which Android app processes do not have.
fn write_cache_config(environment: &HostEnvironment) -> Result<PathBuf, String> {
    let directory = environment.cache_dir.join(CACHE_DIR);
    let path = environment.data_dir.join(CACHE_CONFIG_FILE);
    // A JSON string is also a valid TOML string, Windows backslashes included.
    let directory = json!(directory.to_string_lossy());
    atomic_write(&path, &format!("[cache]\ndirectory = {directory}\n"))?;
    Ok(path)
}

/// Creates the plugin directory, prepares the compile cache, loads plugins, and
/// starts the hot-reload watcher.
pub fn init(environment: HostEnvironment) -> Result<(), String> {
    let dir = environment.data_dir.join("plugins");
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let cache_config = write_cache_config(&environment)?;
    let host = Arc::new(PluginHost {
        data_dir: environment.data_dir,
        dir,
        cache_config,
        locale: environment.locale,
        events: environment.events,
        plugins: RwLock::new(Vec::new()),
        errors: RwLock::new(BTreeMap::new()),
        watcher: Mutex::new(None),
    });
    host.reload();

    let (sender, receiver) = mpsc::channel::<()>();
    // Only changes count: a reload opens the plugin files, so reacting to access
    // events would make every reload trigger the next one.
    let mut watcher = RecommendedWatcher::new(
        move |event: notify::Result<notify::Event>| {
            if event.is_ok() {
                let _ = sender.send(());
            }
        },
        notify::Config::default().with_event_kinds(EventKindMask::CORE),
    )
    .map_err(|error| error.to_string())?;
    watcher
        .watch(&host.dir, RecursiveMode::Recursive)
        .map_err(|error| error.to_string())?;
    *host.watcher.lock().unwrap() = Some(watcher);

    let reload_host = host.clone();
    std::thread::spawn(move || {
        while receiver.recv().is_ok() {
            // Copies arrive as bursts of events; reload once they settle.
            while receiver.recv_timeout(RELOAD_DEBOUNCE).is_ok() {}
            reload_host.reload();
            let _ = (reload_host.events)(CHANGED_EVENT, Value::Null);
        }
    });

    HOST.set(host)
        .map_err(|_| "plugin host already initialized".to_string())
}

fn host() -> Option<&'static Arc<PluginHost>> {
    HOST.get()
}

impl PluginHost {
    fn reload(&self) {
        let mut loaded: Vec<Arc<LoadedPlugin>> = Vec::new();
        let mut errors = BTreeMap::new();
        if let Ok(entries) = std::fs::read_dir(&self.dir) {
            let mut dirs: Vec<PathBuf> = entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| {
                    path.is_dir()
                        && path
                            .file_name()
                            .and_then(|name| name.to_str())
                            .is_some_and(|name| !name.starts_with('.'))
                })
                .collect();
            dirs.sort();
            for path in dirs {
                let folder = path
                    .file_name()
                    .map(|name| name.to_string_lossy().to_string())
                    .unwrap_or_default();
                match self.load_plugin(&path) {
                    Ok(plugin) => {
                        if let Some(existing) = loaded
                            .iter()
                            .find(|item| item.manifest.id == plugin.manifest.id)
                        {
                            let existing_folder = existing
                                .dir
                                .file_name()
                                .map(|name| name.to_string_lossy().to_string())
                                .unwrap_or_default();
                            errors.insert(
                                folder,
                                format!(
                                    "duplicate plugin id '{}' (already loaded from '{}')",
                                    plugin.manifest.id, existing_folder
                                ),
                            );
                        } else {
                            loaded.push(Arc::new(plugin));
                        }
                    }
                    Err(error) => {
                        errors.insert(folder, error);
                    }
                }
            }
        }
        loaded.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
        *self.plugins.write().unwrap() = loaded;
        *self.errors.write().unwrap() = errors;
    }

    fn snapshot(&self) -> Vec<Arc<LoadedPlugin>> {
        self.plugins.read().unwrap().clone()
    }

    fn find(&self, id: &str) -> Result<Arc<LoadedPlugin>, String> {
        self.snapshot()
            .into_iter()
            .find(|plugin| plugin.manifest.id == id)
            .ok_or_else(|| format!("plugin not found: {id}"))
    }

    /// Resolves a plugin's directory on disk by loaded manifest id first, falling
    /// back to a safe single-segment folder name under `plugins/` (for broken
    /// folders shown in the UI by folder name or folders not yet reloaded).
    fn resolve_dir(&self, id: &str) -> Result<PathBuf, String> {
        if let Ok(plugin) = self.find(id) {
            return Ok(plugin.dir.clone());
        }
        resolve_single_folder(&self.dir, id).ok_or_else(|| format!("plugin not found: {id}"))
    }

    fn record_error(&self, id: &str, message: String) {
        self.errors.write().unwrap().insert(id.to_string(), message);
    }

    fn clear_error(&self, id: &str) {
        self.errors.write().unwrap().remove(id);
    }

    /// Calls `hook` on an enabled plugin that declares it. `Ok(None)` means the
    /// plugin does not take part; failures are recorded on the plugin and returned.
    fn call(
        &self,
        plugin: &LoadedPlugin,
        hook: Hook,
        input: &Value,
    ) -> Result<Option<Value>, String> {
        let Some(instance) = plugin.instance.as_ref() else {
            return Ok(None);
        };
        if !plugin.manifest.hooks.contains(&hook) {
            return Ok(None);
        }
        let result = instance
            .lock()
            .unwrap()
            .call::<&str, &str>(hook.export(), &input.to_string())
            .map_err(|error| error.to_string())
            .and_then(|output| {
                serde_json::from_str::<Value>(output).map_err(|error| error.to_string())
            });
        match result {
            Ok(value) => {
                self.clear_error(&plugin.manifest.id);
                Ok(Some(value))
            }
            Err(error) => {
                let message = format!("{}: {error}", hook.export());
                self.record_error(&plugin.manifest.id, message.clone());
                Err(format!("{}: {message}", plugin.manifest.id))
            }
        }
    }

    fn provide(&self, plugin: &LoadedPlugin, input: &Value) -> Result<Option<Value>, String> {
        let interval = Duration::from_millis(
            plugin
                .manifest
                .interval_ms
                .unwrap_or(DEFAULT_PROVIDE_INTERVAL_MS),
        );
        let screen_locked = input.get("screen_locked").and_then(Value::as_bool);
        let screen_interactive = input.get("screen_interactive").and_then(Value::as_bool);
        let do_not_disturb = input.get("do_not_disturb").and_then(Value::as_bool);
        let mut cache = plugin.provide_cache.lock().unwrap();
        if let Some(entry) = cache.as_ref() {
            if entry.at.elapsed() < interval
                && entry.screen_locked == screen_locked
                && entry.screen_interactive == screen_interactive
                && entry.do_not_disturb == do_not_disturb
            {
                return Ok(entry.value.clone());
            }
        }
        let value = self
            .call(plugin, Hook::Provide, input)?
            .filter(|value| !value.is_null());
        *cache = Some(ProvideCacheEntry {
            at: Instant::now(),
            screen_locked,
            screen_interactive,
            do_not_disturb,
            value: value.clone(),
        });
        Ok(value)
    }
}

/// Returns whether an enabled plugin has declared an independent status rewrite.
pub fn has_force_rewrite() -> bool {
    host().is_some_and(|host| {
        host.snapshot()
            .iter()
            .any(|plugin| plugin.manifest.force_rewrite && plugin.instance.is_some())
    })
}

/// Deduplicated broadcast subscriptions across all enabled plugins.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn active_broadcasts() -> Vec<BroadcastSpec> {
    let Some(host) = host() else {
        return Vec::new();
    };
    let mut specs: Vec<BroadcastSpec> = host
        .snapshot()
        .iter()
        .filter(|plugin| plugin.instance.is_some())
        .flat_map(|plugin| plugin.manifest.broadcasts.iter().cloned())
        .collect();
    specs.sort();
    specs.dedup();
    specs
}

/// Clears cached `provide` results for enabled plugins subscribed to `action`,
/// so the next sample tick reads the freshly arrived broadcast immediately.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn invalidate_provide_cache_for_broadcast(action: &str) {
    let Some(host) = host() else {
        return;
    };
    for plugin in host.snapshot() {
        if plugin.instance.is_some()
            && plugin
                .manifest
                .broadcasts
                .iter()
                .any(|spec| spec.action == action)
        {
            *plugin
                .provide_cache
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        }
    }
}

impl PluginHost {
    fn load_plugin(&self, path: &Path) -> Result<LoadedPlugin, String> {
        let manifest = read_manifest(path)?;
        let values = read_values(path, &manifest)?;
        let approval = match std::fs::read_to_string(path.join(APPROVAL_FILE)) {
            Ok(text) => {
                Some(serde_json::from_str::<Approval>(&text).map_err(|error| error.to_string())?)
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(error.to_string()),
        };
        let approved = approval.as_ref() == Some(&Approval::of(&manifest));
        let instance = if approved {
            Some(Mutex::new(self.instantiate(path, &manifest, &values)?))
        } else {
            None
        };
        Ok(LoadedPlugin {
            dir: path.to_path_buf(),
            permissions_changed: approval.is_some() && !approved,
            manifest,
            values,
            instance,
            provide_cache: Mutex::new(None),
        })
    }

    fn instantiate(
        &self,
        path: &Path,
        manifest: &PluginManifest,
        values: &Map<String, Value>,
    ) -> Result<Plugin, String> {
        let mut config = manifest.config.clone();
        for (key, value) in values {
            config.insert(key.clone(), config_text(value));
        }
        let locale = if (self.locale)().is_en() {
            "en-US"
        } else {
            "zh-CN"
        };
        config.insert(LOCALE_CONFIG_KEY.to_string(), locale.to_string());
        config.insert(PID_CONFIG_KEY.to_string(), std::process::id().to_string());
        let offset_minutes = chrono::Local::now().offset().local_minus_utc() / 60;
        config.insert(
            UTC_OFFSET_CONFIG_KEY.to_string(),
            offset_minutes.to_string(),
        );

        // Folders that do not exist on this machine are not mounted.
        let mut mounts = Vec::new();
        for (host_dir, guest_dir) in &manifest.allowed_paths {
            if let Some(expanded) =
                expand_path(host_dir, values).filter(|dir| Path::new(dir).is_dir())
            {
                mounts.push((expanded, PathBuf::from(guest_dir)));
            }
        }
        // Each declared broadcast gets an isolated folder under `<data_dir>/broadcasts/<action>`,
        // mounted into the plugin at `/broadcasts/<action>`.
        for spec in &manifest.broadcasts {
            let host_dir = self.data_dir.join(BROADCASTS_DIR).join(&spec.action);
            if std::fs::create_dir_all(&host_dir).is_ok() && host_dir.is_dir() {
                mounts.push((
                    host_dir.to_string_lossy().to_string(),
                    PathBuf::from(format!("/broadcasts/{}", spec.action)),
                ));
            }
        }

        let wasm_manifest = Manifest::new([Wasm::file(path.join(&manifest.entry))])
            .with_allowed_hosts(manifest.allowed_hosts.clone().into_iter())
            .with_allowed_paths(mounts.into_iter())
            .with_config(config.into_iter())
            .with_timeout(CALL_TIMEOUT)
            .with_memory_max(MEMORY_MAX_PAGES);
        self.compile(
            wasm_manifest,
            plugin_bridge::functions(&manifest.id, &manifest.ipc, &self.events),
        )
    }

    fn compile(&self, manifest: Manifest, functions: Vec<Function>) -> Result<Plugin, String> {
        PluginBuilder::new(manifest)
            .with_wasi(true)
            .with_functions(functions)
            .with_cache_config(&self.cache_config)
            .build()
            .map_err(|error| format!("{error:#}"))
    }
}

fn config_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// Expands `{setting:key}` (one of the plugin's own settings) or a leading
/// `${VAR:-fallback}`, then a leading `~`. Returns `None` for an empty setting
/// or an unset variable without fallback; such folders are not mounted.
fn expand_path(raw: &str, values: &Map<String, Value>) -> Option<String> {
    let value = if let Some(key) = raw
        .strip_prefix("{setting:")
        .and_then(|rest| rest.strip_suffix('}'))
    {
        values.get(key)?.as_str()?.trim().to_string()
    } else if let Some((expression, tail)) =
        raw.strip_prefix("${").and_then(|rest| rest.split_once('}'))
    {
        let (name, fallback) = expression.split_once(":-").unwrap_or((expression, ""));
        let base = std::env::var(name)
            .ok()
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| fallback.to_string());
        if base.is_empty() {
            return None;
        }
        format!("{base}{tail}")
    } else {
        raw.to_string()
    };
    if value.is_empty() {
        return None;
    }
    if value == "~" {
        return std::env::home_dir().map(|home| home.display().to_string());
    }
    if let Some(rest) = value
        .strip_prefix("~/")
        .or_else(|| value.strip_prefix("~\\"))
    {
        return std::env::home_dir().map(|mut home| {
            for segment in rest
                .split(['/', '\\'])
                .filter(|segment| !segment.is_empty())
            {
                home.push(segment);
            }
            home.display().to_string()
        });
    }
    Some(value)
}

fn resolve_single_folder(base: &Path, name: &str) -> Option<PathBuf> {
    if name.is_empty() || name.starts_with('.') {
        return None;
    }
    let mut components = Path::new(name).components();
    let is_single = matches!(
        (components.next(), components.next()),
        (Some(std::path::Component::Normal(_)), None)
    );
    if !is_single {
        return None;
    }
    let candidate = base.join(name);
    candidate.is_dir().then_some(candidate)
}

fn read_manifest(path: &Path) -> Result<PluginManifest, String> {
    parse_manifest(
        &std::fs::read_to_string(path.join(MANIFEST_FILE)).map_err(|error| error.to_string())?,
    )
}

fn parse_manifest(text: &str) -> Result<PluginManifest, String> {
    let manifest: PluginManifest =
        serde_yaml_ng::from_str(text).map_err(|error| error.to_string())?;
    validate_manifest(&manifest)?;
    Ok(manifest)
}

/// Every manifest passes here, whether it is being installed, loaded, or enabled.
fn validate_manifest(manifest: &PluginManifest) -> Result<(), String> {
    validate_id(&manifest.id)?;
    validate_broadcasts(&manifest.broadcasts)?;
    if manifest.platforms.contains(&Platform::CURRENT) {
        return Ok(());
    }
    let declared: Vec<&str> = manifest.platforms.iter().map(|item| item.name()).collect();
    Err(format!(
        "{} does not support {} (platforms: {})",
        manifest.id,
        Platform::CURRENT.name(),
        declared.join(", ")
    ))
}

fn validate_broadcasts(specs: &[BroadcastSpec]) -> Result<(), String> {
    let mut seen = HashSet::new();
    for spec in specs {
        if !is_valid_broadcast_action(&spec.action) {
            return Err(format!("invalid broadcast action: {}", spec.action));
        }
        if !seen.insert(spec.action.as_str()) {
            return Err(format!("duplicate broadcast action: {}", spec.action));
        }
        match (&spec.request_action, &spec.request_package) {
            (Some(req_action), Some(req_package)) => {
                if !is_valid_broadcast_action(req_action) {
                    return Err(format!("invalid broadcast request_action: {req_action}"));
                }
                if !is_valid_android_package(req_package) {
                    return Err(format!("invalid broadcast request_package: {req_package}"));
                }
            }
            (Some(_), None) => {
                return Err(format!(
                    "broadcast '{}' sets request_action without request_package",
                    spec.action
                ));
            }
            (None, Some(_)) => {
                return Err(format!(
                    "broadcast '{}' sets request_package without request_action",
                    spec.action
                ));
            }
            (None, None) => {}
        }
        if let Some(key_extra) = &spec.key_extra {
            if !is_valid_key_extra(key_extra) {
                return Err(format!("invalid broadcast key_extra: {key_extra}"));
            }
        }
    }
    Ok(())
}

fn is_valid_broadcast_action(action: &str) -> bool {
    !action.is_empty()
        && action.len() <= MAX_BROADCAST_ACTION_LEN
        && action.contains('.')
        && !action.starts_with('.')
        && !action.ends_with('.')
        && !action.contains("..")
        && action
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

fn is_valid_android_package(package: &str) -> bool {
    if package.is_empty() || package.len() > MAX_BROADCAST_ACTION_LEN || !package.contains('.') {
        return false;
    }
    package.split('.').all(|segment| {
        let mut chars = segment.chars();
        chars.next().is_some_and(|c| c.is_ascii_alphabetic())
            && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

fn is_valid_key_extra(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= MAX_BROADCAST_KEY_EXTRA_LEN
        && !key.contains("..")
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

fn validate_id(id: &str) -> Result<(), String> {
    let valid = !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if valid {
        Ok(())
    } else {
        Err(format!("invalid plugin id: {id}"))
    }
}

/// Defaults from the manifest, overlaid with what the user saved. Saved keys the
/// manifest no longer declares (after an update) are left out.
fn read_values(path: &Path, manifest: &PluginManifest) -> Result<Map<String, Value>, String> {
    let saved: Map<String, Value> = match std::fs::read_to_string(path.join(SETTINGS_FILE)) {
        Ok(text) => serde_json::from_str(&text).map_err(|error| error.to_string())?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Map::new(),
        Err(error) => return Err(error.to_string()),
    };
    Ok(manifest
        .settings
        .iter()
        .map(|spec| {
            let value = saved
                .get(&spec.key)
                .cloned()
                .unwrap_or_else(|| spec.default.clone());
            (spec.key.clone(), value)
        })
        .collect())
}

fn validate_value(spec: &SettingSpec, value: &Value) -> Result<(), String> {
    let valid = match spec.kind {
        SettingKind::Text => value.is_string(),
        SettingKind::Number => value.is_number(),
        SettingKind::Toggle => value.is_boolean(),
        SettingKind::Select => value
            .as_str()
            .is_some_and(|text| spec.options.iter().any(|option| option.value == text)),
    };
    if valid {
        Ok(())
    } else {
        Err(format!("invalid value for setting {}: {value}", spec.key))
    }
}

fn activity_input(snapshot: &ForegroundSnapshot) -> Value {
    let server = SERVER_CAPABILITIES
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    json!({
        "process_name": snapshot.process_name,
        "process_title": snapshot.process_title,
        "screen_locked": snapshot.screen_locked,
        "screen_interactive": snapshot.screen_interactive,
        "do_not_disturb": snapshot.do_not_disturb,
        "server": server,
    })
}

/// The sample as `plugin` may see it.
fn sample_input(
    plugin: &LoadedPlugin,
    captured: &ForegroundSnapshot,
    reported: &ForegroundSnapshot,
) -> Value {
    activity_input(if plugin.manifest.force_rewrite {
        captured
    } else {
        reported
    })
}

fn server_supports_site_card_css() -> bool {
    SERVER_CAPABILITIES
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
        .and_then(|value| value.get("pluginDisplay"))
        .and_then(|value| value.get("css"))
        .and_then(Value::as_bool)
        == Some(true)
}

fn inject_site_card_css(plugin: &LoadedPlugin, fields: &mut Map<String, Value>) {
    if !server_supports_site_card_css() {
        return;
    }
    let Some(css) = plugin
        .manifest
        .site
        .as_ref()
        .and_then(|site| site.card_css.as_deref())
        .map(str::trim)
        .filter(|css| !css.is_empty())
    else {
        return;
    };
    let Some(plugins) = fields.get_mut("plugins").and_then(Value::as_object_mut) else {
        return;
    };
    let Some(plugin_data) = plugins
        .get_mut(&plugin.manifest.id)
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    let Some(display) = plugin_data
        .get_mut("display")
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    if !display.contains_key("css") {
        display.insert(
            "css".to_string(),
            Value::String(css.chars().take(SITE_CARD_CSS_MAX_LENGTH).collect()),
        );
    }
}

fn apply_status(snapshot: &mut ForegroundSnapshot, status: &Value) {
    if let Some(name) = status.get("process_name").and_then(Value::as_str) {
        snapshot.process_name = name.to_string();
    }
    if let Some(title) = status.get("process_title").and_then(Value::as_str) {
        snapshot.process_title = title.to_string();
    }
}

#[derive(Default)]
pub struct PluginProcessOutcome {
    pub skip: bool,
    pub metadata: Map<String, Value>,
    pub errors: Vec<String>,
}

/// Sample hooks: `provide`, then `transform`, then `metadata`, over one sample.
/// Isolates individual plugin failures so a broken or timed-out plugin never
/// silently stalls native reporting.
///
/// `reported` is what will be sent: fields whose reporting switch is off start
/// empty, and only a rewrite fills them. `captured` has the real values and is
/// shown to `force_rewrite` plugins alone. Both follow every rewrite.
pub fn process(
    mut captured: ForegroundSnapshot,
    reported: &mut ForegroundSnapshot,
    force_rewrite_only: bool,
) -> PluginProcessOutcome {
    let mut outcome = PluginProcessOutcome::default();
    let Some(host) = host() else {
        return outcome;
    };
    let plugins = host.snapshot();
    for plugin in &plugins {
        if force_rewrite_only && !plugin.manifest.force_rewrite {
            continue;
        }
        match host.provide(plugin, &sample_input(plugin, &captured, reported)) {
            Ok(Some(status)) => {
                apply_status(&mut captured, &status);
                apply_status(reported, &status);
            }
            Ok(None) => {}
            Err(error) => outcome.errors.push(error),
        }
    }
    for plugin in &plugins {
        if force_rewrite_only && !plugin.manifest.force_rewrite {
            continue;
        }
        let input = sample_input(plugin, &captured, reported);
        match host.call(plugin, Hook::Transform, &input) {
            Ok(Some(output)) => {
                if output.get("skip").and_then(Value::as_bool) == Some(true) {
                    outcome.skip = true;
                    return outcome;
                }
                apply_status(&mut captured, &output);
                apply_status(reported, &output);
            }
            Ok(None) => {}
            Err(error) => outcome.errors.push(error),
        }
    }
    if force_rewrite_only {
        return outcome;
    }
    for plugin in &plugins {
        let input = sample_input(plugin, &captured, reported);
        match host.call(plugin, Hook::Metadata, &input) {
            Ok(Some(Value::Object(mut fields))) => {
                inject_site_card_css(plugin, &mut fields);
                outcome.metadata.extend(fields);
            }
            Ok(_) => {}
            Err(error) => outcome.errors.push(error),
        }
    }
    outcome
}

/// Outcome of the `before_action` chain.
pub enum Before<T> {
    Proceed(T),
    /// A plugin stopped the action; carries `<plugin id>: <reason>`.
    Cancel(String),
}

fn action_input(action: Action, payload: &impl Serialize) -> Value {
    json!({
        "action": action.name(),
        "payload": serde_json::to_value(payload).expect("action payload serializes to JSON"),
    })
}

/// Runs `before_action` in plugin order. Each plugin sees the payload as left
/// by the previous one and may rewrite it or cancel the action.
pub fn before_action<T: Serialize + DeserializeOwned>(
    action: Action,
    payload: T,
) -> Result<Before<T>, String> {
    let Some(host) = host() else {
        return Ok(Before::Proceed(payload));
    };
    let mut current = payload;
    for plugin in &host.snapshot() {
        let Some(output) =
            host.call(plugin, Hook::BeforeAction, &action_input(action, &current))?
        else {
            continue;
        };
        if output.get("cancel").and_then(Value::as_bool) == Some(true) {
            let reason = output.get("reason").and_then(Value::as_str).unwrap_or("");
            return Ok(Before::Cancel(format!("{}: {reason}", plugin.manifest.id)));
        }
        if let Some(next) = output.get("payload") {
            current = serde_json::from_value(next.clone()).map_err(|error| {
                let message = format!("before_action returned an invalid payload: {error}");
                host.record_error(&plugin.manifest.id, message.clone());
                format!("{}: {message}", plugin.manifest.id)
            })?;
        }
    }
    Ok(Before::Proceed(current))
}

/// Runs `action_middle` right before the built-in handler. The first plugin that
/// returns `{"result": ...}` handles the action, and the built-in handler is skipped.
pub fn action_middle(action: Action, payload: &impl Serialize) -> Result<Option<Value>, String> {
    let Some(host) = host() else {
        return Ok(None);
    };
    let input = action_input(action, payload);
    for plugin in &host.snapshot() {
        if let Some(result) = host
            .call(plugin, Hook::ActionMiddle, &input)?
            .and_then(|output| output.get("result").cloned())
        {
            return Ok(Some(result));
        }
    }
    Ok(None)
}

/// Notifies `after_action` with the outcome. Output is ignored; failures are
/// recorded on the plugin because the action has already finished.
pub fn after_action(action: Action, payload: &impl Serialize, outcome: Result<&Value, &str>) {
    let Some(host) = host() else {
        return;
    };
    let mut input = action_input(action, payload);
    input["ok"] = json!(outcome.is_ok());
    input["result"] = json!(outcome.ok());
    input["error"] = json!(outcome.err());
    for plugin in &host.snapshot() {
        let _ = host.call(plugin, Hook::AfterAction, &input);
    }
}

/// IPC Bridge: forwards a request from the plugin's UI script to its `on_message`.
pub fn bridge_call(id: &str, message: &Value) -> Result<Value, String> {
    let host = require_host()?;
    let plugin = host.find(id)?;
    host.call(&plugin, Hook::OnMessage, message)?
        .ok_or_else(|| format!("{id} is not enabled or does not export on_message"))
}

pub fn list() -> Vec<PluginInfo> {
    let Some(host) = host() else {
        return Vec::new();
    };
    let errors = host.errors.read().unwrap().clone();
    let mut infos: Vec<PluginInfo> = host
        .snapshot()
        .iter()
        .map(|plugin| {
            info(
                &plugin.manifest,
                plugin.values.clone(),
                plugin.instance.is_some(),
                plugin.permissions_changed,
                errors.get(&plugin.manifest.id).cloned(),
            )
        })
        .collect();
    for (folder, error) in errors {
        if !infos.iter().any(|info| info.id == folder) {
            infos.push(PluginInfo {
                id: folder.clone(),
                name: Text::Plain(folder),
                version: String::new(),
                force_rewrite: false,
                site_css: false,
                description: None,
                hooks: Vec::new(),
                permissions: Vec::new(),
                allowed_hosts: Vec::new(),
                allowed_paths: Vec::new(),
                ipc: Vec::new(),
                broadcasts: Vec::new(),
                settings: Vec::new(),
                values: Map::new(),
                ui: None,
                enabled: false,
                permissions_changed: false,
                error: Some(error),
            });
        }
    }
    infos
}

/// Load and call errors of this process's host, keyed by plugin id (or folder name).
#[cfg(target_os = "android")]
pub fn errors() -> BTreeMap<String, String> {
    host()
        .map(|host| host.errors.read().unwrap().clone())
        .unwrap_or_default()
}

#[cfg(target_os = "android")]
pub fn is_initialized() -> bool {
    host().is_some()
}

fn require_host() -> Result<&'static Arc<PluginHost>, String> {
    host().ok_or_else(|| "plugin host is not initialized".to_string())
}

/// Reads the manifest of a `.zip` package (with `plugin.yaml`) or a bare
/// `.wasm` module, whose manifest is generated from its exported hooks.
fn package_manifest(
    host: &PluginHost,
    file_name: &str,
    bytes: &[u8],
) -> Result<PluginManifest, String> {
    if file_name.ends_with(".zip") {
        let mut archive =
            zip::ZipArchive::new(Cursor::new(bytes)).map_err(|error| error.to_string())?;
        let file = archive
            .by_name(MANIFEST_FILE)
            .map_err(|error| error.to_string())?;
        let manifest: PluginManifest =
            serde_yaml_ng::from_reader(file).map_err(|error| error.to_string())?;
        validate_manifest(&manifest)?;
        Ok(manifest)
    } else if file_name.ends_with(".wasm") {
        let id = Path::new(file_name)
            .file_stem()
            .map(|stem| stem.to_string_lossy().to_string())
            .unwrap_or_default();
        validate_id(&id)?;
        let probe = host.compile(Manifest::new([Wasm::data(bytes.to_vec())]), Vec::new())?;
        let manifest = PluginManifest {
            id: id.clone(),
            name: Text::Plain(id),
            version: "0.0.0".to_string(),
            platforms: Platform::desktop(),
            force_rewrite: false,
            site: None,
            description: None,
            entry: WASM_FILE.to_string(),
            hooks: Hook::ALL
                .into_iter()
                .filter(|hook| probe.function_exists(hook.export()))
                .collect(),
            interval_ms: None,
            allowed_hosts: Vec::new(),
            allowed_paths: BTreeMap::new(),
            config: BTreeMap::new(),
            settings: Vec::new(),
            ui: None,
            ipc: Vec::new(),
            broadcasts: Vec::new(),
        };
        validate_manifest(&manifest)?;
        Ok(manifest)
    } else {
        Err(format!("unsupported plugin file: {file_name}"))
    }
}

/// Describes a package without installing it, so the user can review its permissions.
pub fn inspect(file_name: &str, bytes: &[u8]) -> Result<PluginInfo, String> {
    let manifest = package_manifest(require_host()?, file_name, bytes)?;
    let defaults = manifest
        .settings
        .iter()
        .map(|spec| (spec.key.clone(), spec.default.clone()))
        .collect();
    Ok(info(&manifest, defaults, false, false, None))
}

pub fn download(url: &str) -> Result<Vec<u8>, String> {
    reqwest::blocking::get(url)
        .and_then(|response| response.error_for_status())
        .and_then(|response| response.bytes())
        .map(|bytes| bytes.to_vec())
        .map_err(|error| error.to_string())
}

/// Installs a package the user reviewed and approved. Files are unpacked into a
/// hidden staging folder first, so the watcher never sees a half-written plugin.
/// Saved settings of a previous version are kept.
pub fn install(file_name: &str, bytes: &[u8]) -> Result<(), String> {
    let host = require_host()?;
    let manifest = package_manifest(host, file_name, bytes)?;
    let staging = host
        .dir
        .join(format!("{STAGING_PREFIX}{}", uuid::Uuid::new_v4()));
    if file_name.ends_with(".zip") {
        zip::ZipArchive::new(Cursor::new(bytes))
            .and_then(|mut archive| archive.extract(&staging))
            .map_err(|error| error.to_string())?;
    } else {
        std::fs::create_dir_all(&staging).map_err(|error| error.to_string())?;
        std::fs::write(staging.join(WASM_FILE), bytes).map_err(|error| error.to_string())?;
        let yaml = serde_yaml_ng::to_string(&manifest).map_err(|error| error.to_string())?;
        std::fs::write(staging.join(MANIFEST_FILE), yaml).map_err(|error| error.to_string())?;
    }
    write_approval(&staging, &manifest)?;

    let previous_dir = host
        .find(&manifest.id)
        .ok()
        .map(|plugin| plugin.dir.clone());
    let target = host.dir.join(&manifest.id);
    let settings_source = previous_dir
        .as_ref()
        .map(|dir| dir.join(SETTINGS_FILE))
        .filter(|path| path.exists())
        .or_else(|| {
            let path = target.join(SETTINGS_FILE);
            path.exists().then_some(path)
        });
    if let Some(settings_source) = settings_source {
        std::fs::copy(settings_source, staging.join(SETTINGS_FILE))
            .map_err(|error| error.to_string())?;
    }
    if let Some(previous_dir) = previous_dir {
        if previous_dir != target && previous_dir.exists() {
            std::fs::remove_dir_all(&previous_dir).map_err(|error| error.to_string())?;
        }
    }
    if target.exists() {
        std::fs::remove_dir_all(&target).map_err(|error| error.to_string())?;
    }
    std::fs::rename(&staging, &target).map_err(|error| error.to_string())?;
    host.reload();
    Ok(())
}

fn write_approval(path: &Path, manifest: &PluginManifest) -> Result<(), String> {
    let approval =
        serde_json::to_string(&Approval::of(manifest)).map_err(|error| error.to_string())?;
    std::fs::write(path.join(APPROVAL_FILE), approval).map_err(|error| error.to_string())
}

pub fn uninstall(id: &str) -> Result<(), String> {
    let host = require_host()?;
    let path = host.resolve_dir(id)?;
    std::fs::remove_dir_all(&path).map_err(|error| error.to_string())?;
    host.reload();
    Ok(())
}

/// Enabling approves the plugin's current permissions; disabling withdraws the approval.
pub fn set_enabled(id: &str, enabled: bool) -> Result<(), String> {
    validate_id(id)?;
    let host = require_host()?;
    let path = host.resolve_dir(id)?;
    if enabled {
        write_approval(&path, &read_manifest(&path)?)?;
    } else if let Err(error) = std::fs::remove_file(path.join(APPROVAL_FILE)) {
        if error.kind() != std::io::ErrorKind::NotFound {
            return Err(error.to_string());
        }
    }
    host.reload();
    Ok(())
}

/// Saves the settings form; the plugin is reloaded with the new values.
pub fn set_settings(id: &str, values: &Map<String, Value>) -> Result<(), String> {
    validate_id(id)?;
    let host = require_host()?;
    let path = host.resolve_dir(id)?;
    let manifest = read_manifest(&path)?;
    for (key, value) in values {
        let spec = manifest
            .settings
            .iter()
            .find(|spec| &spec.key == key)
            .ok_or_else(|| format!("unknown setting: {key}"))?;
        validate_value(spec, value)?;
    }
    let text = serde_json::to_string_pretty(values).map_err(|error| error.to_string())?;
    std::fs::write(path.join(SETTINGS_FILE), text).map_err(|error| error.to_string())?;
    host.reload();
    Ok(())
}

/// Serves a UI file declared in the manifest of an enabled plugin, with its MIME type.
pub fn ui_asset(id: &str, file: &str) -> Result<(Vec<u8>, &'static str), String> {
    let host = require_host()?;
    let plugin = host.find(id)?;
    if plugin.instance.is_none() {
        return Err(format!("{id} is not enabled"));
    }
    let ui = plugin
        .manifest
        .ui
        .as_ref()
        .ok_or_else(|| format!("{id} has no UI files"))?;
    let mime = if ui.style.as_deref() == Some(file) {
        "text/css"
    } else if ui.script.as_deref() == Some(file) {
        "text/javascript"
    } else {
        return Err(format!("{file} is not declared in plugin.yaml"));
    };
    let bytes = std::fs::read(plugin.dir.join(file)).map_err(|error| error.to_string())?;
    Ok((bytes, mime))
}

/// Handles `waken-plugin://localhost/<id>/<file>` (`http://waken-plugin.localhost/…` on Windows).
/// Module scripts load cross-origin, so the response allows any origin.
pub fn serve_ui(request: tauri::http::Request<Vec<u8>>) -> tauri::http::Response<Vec<u8>> {
    let path = request.uri().path().trim_start_matches('/');
    let result = path
        .split_once('/')
        .ok_or_else(|| format!("invalid plugin asset path: {path}"))
        .and_then(|(id, file)| ui_asset(id, file));
    let builder = tauri::http::Response::builder().header("Access-Control-Allow-Origin", "*");
    match result {
        Ok((bytes, mime)) => builder.status(200).header("Content-Type", mime).body(bytes),
        Err(error) => builder
            .status(404)
            .header("Content-Type", "text/plain")
            .body(error.into_bytes()),
    }
    .expect("plugin asset response is valid")
}

#[cfg(desktop)]
pub fn open_dir() -> Result<(), String> {
    tauri_plugin_opener::open_path(&require_host()?.dir, None::<&str>)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expand_path_normalizes_home_separators() {
        let home = std::env::home_dir().expect("home directory available");
        let expanded = expand_path("${WAKEN_TEST_UNSET_VAR:-~/.claude}", &Map::new())
            .expect("fallback path expands");
        assert_eq!(expanded, home.join(".claude").display().to_string());
    }

    #[test]
    fn resolve_single_folder_allows_versioned_names_and_blocks_traversal() {
        let root =
            std::env::temp_dir().join(format!("waken-plugins-test-{}", uuid::Uuid::new_v4()));
        let versioned = root.join("ai-agent-status-1.0.0");
        std::fs::create_dir_all(&versioned).expect("create test folder");

        assert_eq!(
            resolve_single_folder(&root, "ai-agent-status-1.0.0"),
            Some(versioned.clone())
        );
        assert_eq!(resolve_single_folder(&root, "ai-agent-status"), None);
        assert_eq!(resolve_single_folder(&root, ".."), None);
        assert_eq!(resolve_single_folder(&root, "../other"), None);
        assert_eq!(resolve_single_folder(&root, ".hidden"), None);
        assert_eq!(resolve_single_folder(&root, "a/b"), None);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn validate_broadcasts_accepts_valid_and_rejects_unsafe_specs() {
        let valid = vec![BroadcastSpec {
            action: "com.bandport.health.ACTION_STATE_EVENT".to_string(),
            request_action: Some("com.bandport.health.ACTION_REQUEST_STATE".to_string()),
            request_package: Some("com.bandport.health".to_string()),
            key_extra: Some("event_type".to_string()),
        }];
        assert!(validate_broadcasts(&valid).is_ok());

        let traversal = vec![BroadcastSpec {
            action: "../com.evil.ACTION".to_string(),
            request_action: None,
            request_package: None,
            key_extra: None,
        }];
        assert!(validate_broadcasts(&traversal).is_err());

        let missing_package = vec![BroadcastSpec {
            action: "com.bandport.health.ACTION_STATE_EVENT".to_string(),
            request_action: Some("com.bandport.health.ACTION_REQUEST_STATE".to_string()),
            request_package: None,
            key_extra: None,
        }];
        assert!(validate_broadcasts(&missing_package).is_err());

        let duplicate = vec![
            BroadcastSpec {
                action: "com.example.A".to_string(),
                request_action: None,
                request_package: None,
                key_extra: None,
            },
            BroadcastSpec {
                action: "com.example.A".to_string(),
                request_action: None,
                request_package: None,
                key_extra: None,
            },
        ];
        assert!(validate_broadcasts(&duplicate).is_err());
    }

    #[test]
    fn approval_deserializes_legacy_files_without_broadcasts() {
        let legacy = r#"{"permissions":["network"],"allowed_hosts":["127.0.0.1"],"allowed_paths":{},"ipc":[]}"#;
        let parsed: Approval = serde_json::from_str(legacy).expect("legacy approval parses");
        assert!(parsed.broadcasts.is_empty());
        assert_eq!(parsed.permissions, vec![Permission::Network]);
    }
}
