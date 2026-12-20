//! WASM plugins (Extism) that extend the reporter.
//!
//! Each plugin lives in `<app data>/plugins/<id>/` with a `plugin.yaml`
//! manifest and its `.wasm` entry. The directory is watched: adding,
//! replacing, or removing files reloads every plugin without a restart.
//!
//! A plugin only runs after the user approves its permissions in Settings.
//! The approval is stored next to the plugin; when a reload brings different
//! permissions, the plugin stays off until the user approves it again.
//!
//! Hooks are functions the plugin exports, JSON in and JSON out:
//! - sample hooks run on every sampling tick: `provide`, `transform`, `metadata`
//! - action hooks run around each action: `before_action`, `action_middle`, `after_action`
//!
//! `docs/plugins.md` documents every payload.

use std::collections::BTreeMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant};

use extism::{Manifest, Plugin, Wasm};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use tauri::{AppHandle, Emitter, Manager};

use crate::platform::ForegroundSnapshot;

const MANIFEST_FILE: &str = "plugin.yaml";
const WASM_FILE: &str = "plugin.wasm";
/// Written when the user approves a plugin; holds the approved permissions.
const APPROVAL_FILE: &str = "approval.json";
const STAGING_PREFIX: &str = ".staging-";
const CHANGED_EVENT: &str = "plugins-changed";
const CALL_TIMEOUT: Duration = Duration::from_secs(2);
/// 16 MiB of linear memory (64 KiB pages).
const MEMORY_MAX_PAGES: u32 = 256;
const DEFAULT_PROVIDE_INTERVAL_MS: u64 = 10_000;
const RELOAD_DEBOUNCE: Duration = Duration::from_millis(300);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Hook {
    Provide,
    Transform,
    Metadata,
    BeforeAction,
    ActionMiddle,
    AfterAction,
}

impl Hook {
    const ALL: [Hook; 6] = [
        Hook::Provide,
        Hook::Transform,
        Hook::Metadata,
        Hook::BeforeAction,
        Hook::ActionMiddle,
        Hook::AfterAction,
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

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    pub entry: String,
    pub hooks: Vec<Hook>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interval_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed_hosts: Vec<String>,
    /// Host directory -> path seen by the plugin. Grants file access.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub allowed_paths: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub config: BTreeMap<String, String>,
}

/// Sensitive capabilities derived from a manifest, shown before install and enable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    /// Can send HTTP requests to `allowed_hosts`.
    Network,
    /// Can read and write `allowed_paths`.
    Filesystem,
    /// Receives every action and its result (`after_action`), e.g. to forward it as a webhook.
    ReportAccess,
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
        if self.hooks.contains(&Hook::AfterAction) {
            permissions.push(Permission::ReportAccess);
        }
        if self.hooks.iter().any(|hook| *hook != Hook::AfterAction) {
            permissions.push(Permission::ActivityControl);
        }
        permissions
    }
}

/// What the user approved. A plugin runs only while this matches its manifest.
#[derive(Debug, PartialEq, Eq, Deserialize, Serialize)]
struct Approval {
    permissions: Vec<Permission>,
    allowed_hosts: Vec<String>,
    allowed_paths: BTreeMap<String, String>,
}

impl Approval {
    fn of(manifest: &PluginManifest) -> Self {
        Self {
            permissions: manifest.permissions(),
            allowed_hosts: manifest.allowed_hosts.clone(),
            allowed_paths: manifest.allowed_paths.clone(),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub hooks: Vec<Hook>,
    pub permissions: Vec<Permission>,
    pub allowed_hosts: Vec<String>,
    pub allowed_paths: Vec<String>,
    pub enabled: bool,
    /// Approved before, but the manifest now asks for different permissions.
    pub permissions_changed: bool,
    pub error: Option<String>,
}

fn info(
    manifest: &PluginManifest,
    enabled: bool,
    permissions_changed: bool,
    error: Option<String>,
) -> PluginInfo {
    PluginInfo {
        id: manifest.id.clone(),
        name: manifest.name.clone(),
        version: manifest.version.clone(),
        description: manifest.description.clone(),
        hooks: manifest.hooks.clone(),
        permissions: manifest.permissions(),
        allowed_hosts: manifest.allowed_hosts.clone(),
        allowed_paths: manifest.allowed_paths.keys().cloned().collect(),
        enabled,
        permissions_changed,
        error,
    }
}

struct LoadedPlugin {
    manifest: PluginManifest,
    /// `None` until the current permissions are approved.
    instance: Option<Mutex<Plugin>>,
    permissions_changed: bool,
    provide_cache: Mutex<Option<(Instant, Option<Value>)>>,
}

pub struct PluginHost {
    dir: PathBuf,
    plugins: RwLock<Vec<Arc<LoadedPlugin>>>,
    /// Load and call errors, keyed by plugin id (or folder name).
    errors: RwLock<BTreeMap<String, String>>,
    watcher: Mutex<Option<RecommendedWatcher>>,
}

static HOST: OnceLock<Arc<PluginHost>> = OnceLock::new();

/// Creates the plugin directory, loads plugins, and starts the hot-reload watcher.
pub fn init(app: &AppHandle) -> Result<(), String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join("plugins");
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let host = Arc::new(PluginHost {
        dir,
        plugins: RwLock::new(Vec::new()),
        errors: RwLock::new(BTreeMap::new()),
        watcher: Mutex::new(None),
    });
    host.reload();

    let (sender, receiver) = mpsc::channel::<()>();
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        if event.is_ok() {
            let _ = sender.send(());
        }
    })
    .map_err(|error| error.to_string())?;
    watcher
        .watch(&host.dir, RecursiveMode::Recursive)
        .map_err(|error| error.to_string())?;
    *host.watcher.lock().unwrap() = Some(watcher);

    let reload_host = host.clone();
    let app = app.clone();
    std::thread::spawn(move || {
        while receiver.recv().is_ok() {
            // Copies arrive as bursts of events; reload once they settle.
            while receiver.recv_timeout(RELOAD_DEBOUNCE).is_ok() {}
            reload_host.reload();
            let _ = app.emit(CHANGED_EVENT, ());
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
        let mut loaded = Vec::new();
        let mut errors = BTreeMap::new();
        if let Ok(entries) = std::fs::read_dir(&self.dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                let folder = entry.file_name().to_string_lossy().to_string();
                if !path.is_dir() || folder.starts_with('.') {
                    continue;
                }
                match load_plugin(&path) {
                    Ok(plugin) => loaded.push(Arc::new(plugin)),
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

    fn record_error(&self, id: &str, message: String) {
        self.errors.write().unwrap().insert(id.to_string(), message);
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
        result.map(Some).map_err(|error| {
            let message = format!("{}: {error}", hook.export());
            self.record_error(&plugin.manifest.id, message.clone());
            format!("{}: {message}", plugin.manifest.id)
        })
    }

    fn provide(&self, plugin: &LoadedPlugin) -> Result<Option<Value>, String> {
        let interval = Duration::from_millis(
            plugin
                .manifest
                .interval_ms
                .unwrap_or(DEFAULT_PROVIDE_INTERVAL_MS),
        );
        let mut cache = plugin.provide_cache.lock().unwrap();
        if let Some((at, value)) = cache.as_ref() {
            if at.elapsed() < interval {
                return Ok(value.clone());
            }
        }
        let value = self
            .call(plugin, Hook::Provide, &Value::Null)?
            .filter(|value| !value.is_null());
        *cache = Some((Instant::now(), value.clone()));
        Ok(value)
    }
}

fn load_plugin(path: &Path) -> Result<LoadedPlugin, String> {
    let manifest = read_manifest(path)?;
    let approval = match std::fs::read_to_string(path.join(APPROVAL_FILE)) {
        Ok(text) => {
            Some(serde_json::from_str::<Approval>(&text).map_err(|error| error.to_string())?)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.to_string()),
    };
    let approved = approval.as_ref() == Some(&Approval::of(&manifest));
    let instance = if approved {
        Some(Mutex::new(instantiate(path, &manifest)?))
    } else {
        None
    };
    Ok(LoadedPlugin {
        permissions_changed: approval.is_some() && !approved,
        manifest,
        instance,
        provide_cache: Mutex::new(None),
    })
}

fn instantiate(path: &Path, manifest: &PluginManifest) -> Result<Plugin, String> {
    let wasm_manifest = Manifest::new([Wasm::file(path.join(&manifest.entry))])
        .with_allowed_hosts(manifest.allowed_hosts.clone().into_iter())
        .with_allowed_paths(
            manifest
                .allowed_paths
                .iter()
                .map(|(host, guest)| (host.clone(), PathBuf::from(guest))),
        )
        .with_config(manifest.config.clone().into_iter())
        .with_timeout(CALL_TIMEOUT)
        .with_memory_max(MEMORY_MAX_PAGES);
    Plugin::new(&wasm_manifest, [], true).map_err(|error| error.to_string())
}

fn read_manifest(path: &Path) -> Result<PluginManifest, String> {
    parse_manifest(
        &std::fs::read_to_string(path.join(MANIFEST_FILE)).map_err(|error| error.to_string())?,
    )
}

fn parse_manifest(text: &str) -> Result<PluginManifest, String> {
    let manifest: PluginManifest =
        serde_yaml_ng::from_str(text).map_err(|error| error.to_string())?;
    validate_id(&manifest.id)?;
    Ok(manifest)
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

fn activity_input(snapshot: &ForegroundSnapshot) -> Value {
    json!({
        "process_name": snapshot.process_name,
        "process_title": snapshot.process_title,
        "screen_locked": snapshot.screen_locked,
        "screen_interactive": snapshot.screen_interactive,
    })
}

fn apply_status(snapshot: &mut ForegroundSnapshot, status: &Value) {
    if let Some(name) = status.get("process_name").and_then(Value::as_str) {
        snapshot.process_name = name.to_string();
    }
    if let Some(title) = status.get("process_title").and_then(Value::as_str) {
        snapshot.process_title = title.to_string();
    }
}

/// Sample hooks: `provide`, then `transform`, then `metadata`, over one sample.
/// Returns whether to skip the sample and the metadata to merge into the report.
pub fn process(snapshot: &mut ForegroundSnapshot) -> Result<(bool, Map<String, Value>), String> {
    let Some(host) = host() else {
        return Ok((false, Map::new()));
    };
    let plugins = host.snapshot();
    for plugin in &plugins {
        if let Some(status) = host.provide(plugin)? {
            apply_status(snapshot, &status);
        }
    }
    for plugin in &plugins {
        if let Some(output) = host.call(plugin, Hook::Transform, &activity_input(snapshot))? {
            if output.get("skip").and_then(Value::as_bool) == Some(true) {
                return Ok((true, Map::new()));
            }
            apply_status(snapshot, &output);
        }
    }
    let mut metadata = Map::new();
    for plugin in &plugins {
        if let Some(Value::Object(fields)) =
            host.call(plugin, Hook::Metadata, &activity_input(snapshot))?
        {
            metadata.extend(fields);
        }
    }
    Ok((false, metadata))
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
                name: folder,
                version: String::new(),
                description: String::new(),
                hooks: Vec::new(),
                permissions: Vec::new(),
                allowed_hosts: Vec::new(),
                allowed_paths: Vec::new(),
                enabled: false,
                permissions_changed: false,
                error: Some(error),
            });
        }
    }
    infos
}

fn require_host() -> Result<&'static Arc<PluginHost>, String> {
    host().ok_or_else(|| "plugin host is not initialized".to_string())
}

/// Reads the manifest of a `.zip` package (with `plugin.yaml`) or a bare
/// `.wasm` module, whose manifest is generated from its exported hooks.
fn package_manifest(file_name: &str, bytes: &[u8]) -> Result<PluginManifest, String> {
    if file_name.ends_with(".zip") {
        let mut archive =
            zip::ZipArchive::new(Cursor::new(bytes)).map_err(|error| error.to_string())?;
        let file = archive
            .by_name(MANIFEST_FILE)
            .map_err(|error| error.to_string())?;
        let manifest: PluginManifest =
            serde_yaml_ng::from_reader(file).map_err(|error| error.to_string())?;
        validate_id(&manifest.id)?;
        Ok(manifest)
    } else if file_name.ends_with(".wasm") {
        let id = Path::new(file_name)
            .file_stem()
            .map(|stem| stem.to_string_lossy().to_string())
            .unwrap_or_default();
        validate_id(&id)?;
        let probe = Plugin::new(&Manifest::new([Wasm::data(bytes.to_vec())]), [], true)
            .map_err(|error| error.to_string())?;
        Ok(PluginManifest {
            id: id.clone(),
            name: id,
            version: "0.0.0".to_string(),
            description: String::new(),
            entry: WASM_FILE.to_string(),
            hooks: Hook::ALL
                .into_iter()
                .filter(|hook| probe.function_exists(hook.export()))
                .collect(),
            interval_ms: None,
            allowed_hosts: Vec::new(),
            allowed_paths: BTreeMap::new(),
            config: BTreeMap::new(),
        })
    } else {
        Err(format!("unsupported plugin file: {file_name}"))
    }
}

/// Describes a package without installing it, so the user can review its permissions.
pub fn inspect(file_name: &str, bytes: &[u8]) -> Result<PluginInfo, String> {
    Ok(info(
        &package_manifest(file_name, bytes)?,
        false,
        false,
        None,
    ))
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
pub fn install(file_name: &str, bytes: &[u8]) -> Result<(), String> {
    let host = require_host()?;
    let manifest = package_manifest(file_name, bytes)?;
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

    let target = host.dir.join(&manifest.id);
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
    validate_id(id)?;
    let host = require_host()?;
    std::fs::remove_dir_all(host.dir.join(id)).map_err(|error| error.to_string())?;
    host.reload();
    Ok(())
}

/// Enabling approves the plugin's current permissions; disabling withdraws the approval.
pub fn set_enabled(id: &str, enabled: bool) -> Result<(), String> {
    validate_id(id)?;
    let host = require_host()?;
    let path = host.dir.join(id);
    if enabled {
        write_approval(&path, &read_manifest(&path)?)?;
    } else {
        std::fs::remove_file(path.join(APPROVAL_FILE)).map_err(|error| error.to_string())?;
    }
    host.reload();
    Ok(())
}

pub fn open_dir() -> Result<(), String> {
    tauri_plugin_opener::open_path(&require_host()?.dir, None::<&str>)
        .map_err(|error| error.to_string())
}
