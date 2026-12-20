//! IPC Bridge: how plugins talk to their UI script and to local programs.
//!
//! Every message is JSON in the classic request/response shape: host functions
//! take one JSON object and return `{"result": ...}` or `{"error": {"message": "..."}}`,
//! the same shape a plugin's `on_message` returns to its UI script.
//!
//! Host functions (Extism namespace `extism:host/user`, one JSON string in and out):
//! - `waken_emit {"method", "params"}`: sends an event to the plugin's UI script
//! - `waken_ipc_open {"endpoint"}` -> handle: connects to an endpoint declared in `ipc`
//! - `waken_ipc_write {"handle", "data"}`: writes base64 `data`
//! - `waken_ipc_read {"handle", "timeout_ms"}` -> base64 data, or `null` on timeout
//! - `waken_ipc_close {"handle"}`

use std::collections::HashMap;
use std::io::{Read, Write};
use std::time::Duration;

use base64::Engine;
use extism::{CurrentPlugin, Function, UserData, Val, PTR};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter};

/// Tauri event that carries `{"plugin", "message"}` to UI scripts.
pub const BRIDGE_EVENT: &str = "plugin-bridge";
const MAX_READ_TIMEOUT_MS: u64 = 1000;
const READ_BUFFER: usize = 64 * 1024;

/// Per-plugin state shared by its host functions. Dropping it (plugin reload or
/// uninstall) closes every connection the plugin opened.
pub struct BridgeState {
    plugin_id: String,
    endpoints: Vec<String>,
    app: AppHandle,
    connections: HashMap<u64, Connection>,
    next_handle: u64,
}

type Operation = fn(&mut BridgeState, &Value) -> Result<Value, String>;

pub fn functions(plugin_id: &str, endpoints: &[String], app: &AppHandle) -> Vec<Function> {
    let state = UserData::new(BridgeState {
        plugin_id: plugin_id.to_string(),
        endpoints: endpoints.to_vec(),
        app: app.clone(),
        connections: HashMap::new(),
        next_handle: 0,
    });
    let operations: [(&str, Operation); 5] = [
        ("waken_emit", emit),
        ("waken_ipc_open", ipc_open),
        ("waken_ipc_write", ipc_write),
        ("waken_ipc_read", ipc_read),
        ("waken_ipc_close", ipc_close),
    ];
    operations
        .into_iter()
        .map(|(name, operation)| {
            Function::new(
                name,
                [PTR],
                [PTR],
                state.clone(),
                move |plugin, inputs, outputs, state| {
                    respond(plugin, inputs, outputs, state, operation)
                },
            )
        })
        .collect()
}

fn respond(
    plugin: &mut CurrentPlugin,
    inputs: &[Val],
    outputs: &mut [Val],
    state: UserData<BridgeState>,
    operation: Operation,
) -> Result<(), extism::Error> {
    let input: String = plugin.memory_get_val(&inputs[0])?;
    let state = state.get()?;
    let mut state = state.lock().unwrap();
    let response = match serde_json::from_str::<Value>(&input)
        .map_err(|error| error.to_string())
        .and_then(|request| operation(&mut state, &request))
    {
        Ok(result) => json!({ "result": result }),
        Err(message) => json!({ "error": { "message": message } }),
    };
    let handle = plugin.memory_new(response.to_string())?;
    outputs[0] = plugin.memory_to_val(handle);
    Ok(())
}

fn field<'a>(request: &'a Value, name: &str) -> Result<&'a Value, String> {
    request
        .get(name)
        .ok_or_else(|| format!("missing field: {name}"))
}

fn handle_of(request: &Value) -> Result<u64, String> {
    field(request, "handle")?
        .as_u64()
        .ok_or_else(|| "handle must be a number".to_string())
}

fn emit(state: &mut BridgeState, request: &Value) -> Result<Value, String> {
    state
        .app
        .emit(
            BRIDGE_EVENT,
            json!({ "plugin": state.plugin_id, "message": request }),
        )
        .map_err(|error| error.to_string())?;
    Ok(Value::Null)
}

/// `discord-ipc-*` matches `discord-ipc-0` … ; other patterns match exactly.
fn endpoint_allowed(patterns: &[String], endpoint: &str) -> bool {
    patterns
        .iter()
        .any(|pattern| match pattern.strip_suffix('*') {
            Some(prefix) => endpoint.starts_with(prefix),
            None => pattern == endpoint,
        })
}

fn ipc_open(state: &mut BridgeState, request: &Value) -> Result<Value, String> {
    let endpoint = field(request, "endpoint")?
        .as_str()
        .ok_or_else(|| "endpoint must be a string".to_string())?;
    if endpoint.contains(['/', '\\']) || !endpoint_allowed(&state.endpoints, endpoint) {
        return Err(format!(
            "endpoint is not declared in plugin.yaml: {endpoint}"
        ));
    }
    let connection = Connection::open(endpoint)?;
    state.next_handle += 1;
    state.connections.insert(state.next_handle, connection);
    Ok(json!(state.next_handle))
}

fn connection<'a>(
    state: &'a mut BridgeState,
    request: &Value,
) -> Result<&'a mut Connection, String> {
    let handle = handle_of(request)?;
    state
        .connections
        .get_mut(&handle)
        .ok_or_else(|| format!("unknown handle: {handle}"))
}

fn ipc_write(state: &mut BridgeState, request: &Value) -> Result<Value, String> {
    let data = field(request, "data")?
        .as_str()
        .ok_or_else(|| "data must be a base64 string".to_string())?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|error| error.to_string())?;
    connection(state, request)?.write(&bytes)?;
    Ok(Value::Null)
}

fn ipc_read(state: &mut BridgeState, request: &Value) -> Result<Value, String> {
    let timeout_ms = field(request, "timeout_ms")?
        .as_u64()
        .ok_or_else(|| "timeout_ms must be a number".to_string())?;
    if timeout_ms > MAX_READ_TIMEOUT_MS {
        return Err(format!("timeout_ms must be at most {MAX_READ_TIMEOUT_MS}"));
    }
    let data = connection(state, request)?.read(Duration::from_millis(timeout_ms))?;
    Ok(data.map_or(Value::Null, |bytes| {
        json!(base64::engine::general_purpose::STANDARD.encode(bytes))
    }))
}

fn ipc_close(state: &mut BridgeState, request: &Value) -> Result<Value, String> {
    let handle = handle_of(request)?;
    state
        .connections
        .remove(&handle)
        .ok_or_else(|| format!("unknown handle: {handle}"))?;
    Ok(Value::Null)
}

#[cfg(windows)]
struct Connection(std::fs::File);

#[cfg(windows)]
impl Connection {
    fn open(endpoint: &str) -> Result<Self, String> {
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(format!(r"\\.\pipe\{endpoint}"))
            .map(Self)
            .map_err(|error| error.to_string())
    }

    fn write(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.0.write_all(bytes).map_err(|error| error.to_string())
    }

    /// Named pipes have no read timeout, so poll for available bytes first.
    fn read(&mut self, timeout: Duration) -> Result<Option<Vec<u8>>, String> {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::System::Pipes::PeekNamedPipe;

        const POLL: Duration = Duration::from_millis(10);
        let deadline = std::time::Instant::now() + timeout;
        loop {
            let mut available = 0u32;
            unsafe {
                PeekNamedPipe(
                    HANDLE(self.0.as_raw_handle()),
                    None,
                    0,
                    None,
                    Some(&mut available),
                    None,
                )
            }
            .map_err(|error| error.to_string())?;
            if available > 0 {
                let mut buffer = vec![0u8; (available as usize).min(READ_BUFFER)];
                let read = self
                    .0
                    .read(&mut buffer)
                    .map_err(|error| error.to_string())?;
                buffer.truncate(read);
                return Ok(Some(buffer));
            }
            if std::time::Instant::now() >= deadline {
                return Ok(None);
            }
            std::thread::sleep(POLL);
        }
    }
}

#[cfg(unix)]
struct Connection(std::os::unix::net::UnixStream);

#[cfg(unix)]
impl Connection {
    /// Looks for the socket in the same places Discord and other local apps use.
    fn open(endpoint: &str) -> Result<Self, String> {
        let directories = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
            .into_iter()
            .filter_map(|name| std::env::var(name).ok())
            .chain(std::iter::once("/tmp".to_string()));
        for directory in directories {
            let path = std::path::Path::new(&directory).join(endpoint);
            if let Ok(stream) = std::os::unix::net::UnixStream::connect(&path) {
                return Ok(Self(stream));
            }
        }
        Err(format!("no socket found for {endpoint}"))
    }

    fn write(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.0.write_all(bytes).map_err(|error| error.to_string())
    }

    fn read(&mut self, timeout: Duration) -> Result<Option<Vec<u8>>, String> {
        if timeout.is_zero() {
            self.0
                .set_nonblocking(true)
                .map_err(|error| error.to_string())?;
        } else {
            self.0
                .set_nonblocking(false)
                .and_then(|()| self.0.set_read_timeout(Some(timeout)))
                .map_err(|error| error.to_string())?;
        }
        let mut buffer = vec![0u8; READ_BUFFER];
        match self.0.read(&mut buffer) {
            Ok(read) => {
                buffer.truncate(read);
                Ok(Some(buffer))
            }
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                Ok(None)
            }
            Err(error) => Err(error.to_string()),
        }
    }
}
