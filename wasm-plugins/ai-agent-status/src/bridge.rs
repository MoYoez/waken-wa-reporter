//! Usage collection and status text, ported from the client's former built-in
//! AI agent bridge. File reads go through WASI and see only the folders mounted
//! by `allowed_paths`.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    io::{BufRead, BufReader, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant, UNIX_EPOCH},
};

use chrono::{DateTime, NaiveDate};
use extism_pdk::{http, HttpRequest};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};

use crate::config::{AiAgentBridgeConfig, BackendLocale};

/// What the plugin reports; serialized for the UI preview.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiAgentStatusPreview {
    pub enabled: bool,
    pub active: bool,
    pub character: String,
    pub mood: String,
    pub active_sources: Vec<String>,
    pub today_tokens: Option<u64>,
    pub today_turns: u64,
    pub bowls_stacked: u8,
    pub magpie_online: bool,
    pub process_name: String,
    pub process_title: String,
}

pub struct AiAgentOverlay {
    pub preview: AiAgentStatusPreview,
    pub metadata_value: Value,
    /// Display rows for servers with plugin cards (metadata.plugins.<id>.display).
    pub display: Value,
}

const PERSONAS: [(&str, &str, &str); 8] = [
    ("whale", "肥鱼", "Chubby Whale"),
    ("claude", "Claude娘", "Claude"),
    ("gpt", "GPT酱", "GPT"),
    ("gemini", "双子酱", "Gemini"),
    ("kimi", "Kimi喵", "Kimi"),
    ("qwen", "千问酱", "Qwen"),
    ("grok", "Grok君", "Grok"),
    ("glm", "智谱酱", "GLM"),
];

const SOURCES: [(&str, &str); 8] = [
    ("codex", "Codex"),
    ("claude", "Claude"),
    ("cursor", "Cursor"),
    ("trae", "Trae"),
    ("magpie", "Magpie"),
    ("whale", "Whale"),
    ("gemini", "Gemini"),
    ("kimi", "Kimi"),
];

pub fn scrub_sensitive_text(input: &str, max_chars: usize) -> String {
    let clean: String = input
        .chars()
        .filter_map(|ch| match ch {
            '\r' | '\n' | '\t' => Some(' '),
            '\u{ad}'
            | '\u{180e}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{feff}' => None,
            _ if ch.is_control() => None,
            _ => Some(ch),
        })
        .collect();
    let mut words = Vec::new();
    for word in clean.split_whitespace() {
        let lower = word.to_ascii_lowercase();
        if lower.contains('\\')
            || lower.contains(":/")
            || [
                "~/",
                "/users/",
                "/home/",
                "/root/",
                "/etc/",
                "/var/",
                "/tmp/",
                "/opt/",
                "/mnt/",
                "/usr/",
                "/private/",
            ]
            .iter()
            .any(|path| lower.contains(path))
        {
            words.push("[path]");
            break;
        }
        if lower.contains("bearer") {
            words.push("[redacted]");
            break;
        }
        if word.contains('@') {
            words.push("[email]");
        } else if ["sk-", "pk-", "ghp_", "gho_", "xoxb-", "aiza"]
            .iter()
            .any(|prefix| lower.contains(prefix))
        {
            words.push("[redacted]");
        } else {
            words.push(word);
        }
    }
    words.join(" ").chars().take(max_chars).collect()
}

pub fn detect_character_from_group_name(name: &str) -> Option<&'static str> {
    let lower = name.to_ascii_lowercase();
    PERSONAS
        .iter()
        .find(|(id, zh, _)| lower.contains(id) || name.contains(zh))
        .map(|persona| persona.0)
        .or_else(|| lower.contains("deepseek").then_some("whale"))
}

fn display_tokens(tokens: u64, granularity: &str) -> Option<u64> {
    match granularity {
        "bucket" => None,
        "exact" => Some(tokens),
        _ => Some((tokens.saturating_add(500) / 1000) * 1000),
    }
}

pub fn format_token_count(tokens: u64, granularity: &str, is_en: bool) -> String {
    match display_tokens(tokens, granularity) {
        None => {
            let labels = if is_en {
                ["standby", "light snack", "full steam", "feasting"]
            } else {
                ["待机省电", "轻度干饭", "火力全开", "狂炫白饭"]
            };
            labels[match tokens {
                0 => 0,
                1..100_000 => 1,
                100_000..500_000 => 2,
                _ => 3,
            }]
            .into()
        }
        Some(count) if granularity == "exact" || tokens == 0 => format!("{count} tokens"),
        Some(_) if tokens < 1000 => "<1k tokens".into(),
        Some(count) => format!("{}k tokens", count / 1000),
    }
}

fn plain_metadata(path: &Path) -> Option<fs::Metadata> {
    let metadata = fs::symlink_metadata(path).ok()?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & 0x400 != 0 {
            return None;
        }
    }
    (!metadata.is_symlink()).then_some(metadata)
}

fn readable_directory(path: &Path) -> bool {
    !path.as_os_str().is_empty()
        && !path
            .iter()
            .any(|part| part.eq_ignore_ascii_case("supplier"))
        && plain_metadata(path).is_some_and(|metadata| metadata.is_dir())
}

fn read_json<Record: DeserializeOwned>(path: &Path) -> Option<Record> {
    let metadata = plain_metadata(path)?;
    if !metadata.is_file() || metadata.len() > 1024 * 1024 {
        return None;
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(1024 * 1024)
        .read_to_end(&mut bytes)
        .ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn read_lines<Record: DeserializeOwned>(path: &Path, limit: u64, mut consume: impl FnMut(Record)) {
    let Some(metadata) = plain_metadata(path).filter(fs::Metadata::is_file) else {
        return;
    };
    let Ok(mut file) = fs::File::open(path) else {
        return;
    };
    let offset = metadata.len().saturating_sub(limit);
    if file.seek(SeekFrom::Start(offset)).is_err() {
        return;
    }
    let mut reader = BufReader::new(file.take(metadata.len() - offset));
    let mut bytes = Vec::new();
    const MAX_LINE: u64 = 4 * 1024 * 1024;
    loop {
        bytes.clear();
        match reader.by_ref().take(MAX_LINE).read_until(b'\n', &mut bytes) {
            Ok(0) | Err(_) => break,
            Ok(size) if size as u64 == MAX_LINE && !bytes.ends_with(b"\n") => {
                if reader.skip_until(b'\n').is_err() {
                    break;
                }
            }
            Ok(_) => {
                if let Ok(record) = serde_json::from_slice(&bytes) {
                    consume(record);
                }
            }
        }
    }
}

/// Each call reads at most this long, so it stays inside the host's 2-second
/// call limit. Large logs are caught up over the next calls.
const READ_BUDGET: Duration = Duration::from_millis(1200);
const MAX_LINE: u64 = 4 * 1024 * 1024;

/// Reads complete lines after `offset` until the end of the file or `deadline`
/// and returns the offset to continue from. A last line without a newline is
/// still being written and is left for the next call.
fn read_new_lines<Record: DeserializeOwned>(
    path: &Path,
    offset: u64,
    deadline: Instant,
    mut consume: impl FnMut(Record),
) -> u64 {
    let Some(length) = plain_metadata(path)
        .filter(fs::Metadata::is_file)
        .map(|metadata| metadata.len())
    else {
        return offset;
    };
    let Ok(mut file) = fs::File::open(path) else {
        return offset;
    };
    if file.seek(SeekFrom::Start(offset)).is_err() {
        return offset;
    }
    let mut reader = BufReader::new(file.take(length.saturating_sub(offset)));
    let mut position = offset;
    let mut bytes = Vec::new();
    while Instant::now() < deadline {
        bytes.clear();
        let Ok(size) = reader.by_ref().take(MAX_LINE).read_until(b'\n', &mut bytes) else {
            break;
        };
        if size == 0 {
            break;
        }
        if !bytes.ends_with(b"\n") {
            if size as u64 != MAX_LINE {
                break;
            }
            // An overlong line is skipped like the original reader does.
            match reader.skip_until(b'\n') {
                Ok(skipped) => position += size as u64 + skipped as u64,
                Err(_) => break,
            }
            continue;
        }
        position += size as u64;
        if let Ok(record) = serde_json::from_slice(&bytes) {
            consume(record);
        }
    }
    position
}

fn recent_files(root: &Path, now_ms: i64) -> Vec<PathBuf> {
    let mut pending = vec![root.to_owned()];
    let mut files = Vec::new();
    while let Some(folder) = pending.pop() {
        if !readable_directory(&folder) {
            continue;
        }
        let Ok(entries) = fs::read_dir(folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                pending.push(path);
            } else if kind.is_file() && path.extension().is_some_and(|ext| ext == "jsonl") {
                let Some(modified) = entry
                    .metadata()
                    .ok()
                    .and_then(|metadata| metadata.modified().ok())
                    .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                else {
                    continue;
                };
                let age = now_ms.saturating_sub(modified.as_millis() as i64);
                if (0..=36 * 3_600_000).contains(&age) {
                    files.push((modified, path));
                }
            }
        }
    }
    files.sort_unstable_by(|left, right| right.cmp(left));
    files.into_iter().take(40).map(|(_, path)| path).collect()
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Timestamp {
    Number(i64),
    Text(String),
}

impl Timestamp {
    fn millis(&self) -> Option<i64> {
        match self {
            Self::Number(time) if *time < 0 => None,
            Self::Number(time) if *time < 100_000_000_000 => Some(time * 1000),
            Self::Number(time) => Some(*time),
            Self::Text(text) => Some(DateTime::parse_from_rfc3339(text).ok()?.timestamp_millis()),
        }
    }
}

#[derive(Default)]
struct Stats {
    tokens: u64,
    turns: u64,
    latest: Option<i64>,
}

fn local_day(ms: i64) -> Option<NaiveDate> {
    DateTime::from_timestamp_millis(ms + crate::config::utc_offset_ms())
        .map(|date| date.date_naive())
}

impl Stats {
    fn record_today(&mut self, timestamp: &Timestamp, now_ms: i64) -> bool {
        let Some(time) = timestamp.millis().filter(|time| *time <= now_ms) else {
            return false;
        };
        self.latest = self.latest.max(Some(time));
        local_day(time) == local_day(now_ms)
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Usage {
    #[serde(alias = "total", alias = "totalTokens")]
    total_tokens: u64,
    #[serde(alias = "input", alias = "inputTokens")]
    input_tokens: u64,
    #[serde(alias = "output", alias = "outputTokens")]
    output_tokens: u64,
    #[serde(alias = "cached")]
    cached_input_tokens: u64,
    #[serde(alias = "reasoning")]
    reasoning_output_tokens: u64,
}

impl Usage {
    fn count(&self) -> u64 {
        if self.total_tokens != 0 {
            return self.total_tokens;
        }
        self.input_tokens
            .max(self.cached_input_tokens)
            .saturating_add(self.output_tokens.max(self.reasoning_output_tokens))
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct CodexInfo {
    last_token_usage: Option<Usage>,
    total_token_usage: Option<Usage>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct CodexPayload {
    #[serde(rename = "type")]
    kind: String,
    response_id: Option<String>,
    usage: Option<Usage>,
    turn_token_usage: Option<Usage>,
    last_token_usage: Option<Usage>,
    info: Option<CodexInfo>,
    total_tokens: Option<u64>,
}

#[derive(Deserialize)]
struct CodexEvent {
    timestamp: Timestamp,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    payload: CodexPayload,
}

/// Counters for one Codex session file, as of `offset`.
#[derive(Default)]
struct CodexFile {
    offset: u64,
    started: u64,
    completed: u64,
    records: u64,
    record_tokens: u64,
    has_records: bool,
    legacy: u64,
}

#[derive(Default)]
struct CodexProgress {
    files: HashMap<PathBuf, CodexFile>,
    responses: HashSet<String>,
    latest: Option<i64>,
}

fn collect_codex(
    progress: &mut CodexProgress,
    root: &Path,
    now_ms: i64,
    deadline: Instant,
) -> Stats {
    let CodexProgress {
        files,
        responses,
        latest,
    } = progress;
    for path in recent_files(root, now_ms) {
        let file = files.entry(path.clone()).or_default();
        let mut tracker = Stats {
            latest: *latest,
            ..Stats::default()
        };
        file.offset = read_new_lines(&path, file.offset, deadline, |event: CodexEvent| {
            let payload = event.payload;
            let kind = if event.kind == "event_msg" {
                &payload.kind
            } else {
                &event.kind
            };
            let kind = kind.as_str();
            if !matches!(
                kind,
                "task_started"
                    | "task_complete"
                    | "turn_context"
                    | "token_usage_record"
                    | "token_count"
            ) {
                return;
            }
            file.has_records |= kind == "token_usage_record";
            if !tracker.record_today(&event.timestamp, now_ms) {
                return;
            }
            match kind {
                "task_started" => file.started += 1,
                "task_complete" => file.completed += 1,
                "token_usage_record" => {
                    if payload
                        .response_id
                        .is_some_and(|id| !id.is_empty() && !responses.insert(id))
                    {
                        return;
                    }
                    file.records += 1;
                    let tokens = payload
                        .usage
                        .or(payload.turn_token_usage)
                        .map_or(payload.total_tokens.unwrap_or_default(), |usage| {
                            usage.count()
                        });
                    file.record_tokens = file.record_tokens.saturating_add(tokens);
                }
                "token_count" => {
                    let info = payload.info.unwrap_or_default();
                    if let Some(usage) = info
                        .last_token_usage
                        .or(payload.last_token_usage)
                        .or(payload.usage)
                        .or(payload.turn_token_usage)
                    {
                        file.legacy = file.legacy.saturating_add(usage.count());
                    } else if let Some(total) = info.total_token_usage {
                        file.legacy = file.legacy.max(total.count());
                    }
                }
                _ => {}
            }
        });
        *latest = tracker.latest;
    }
    let mut stats = Stats {
        latest: *latest,
        ..Stats::default()
    };
    for file in files.values() {
        stats.turns += if file.completed > 0 {
            file.completed
        } else if file.started > 0 {
            file.started
        } else {
            file.records
        };
        stats.tokens = stats.tokens.saturating_add(file.record_tokens);
        if !file.has_records {
            stats.tokens = stats.tokens.saturating_add(file.legacy);
        }
    }
    stats
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct ClaudeUsage {
    input_tokens: u64,
    output_tokens: u64,
    cache_read_input_tokens: u64,
    cache_creation_input_tokens: u64,
}

#[derive(Deserialize)]
struct ClaudeMessage {
    id: Option<String>,
    usage: Option<ClaudeUsage>,
}

#[derive(Deserialize)]
struct ClaudeEvent {
    timestamp: Timestamp,
    #[serde(rename = "type")]
    kind: String,
    subtype: Option<String>,
    message: Option<ClaudeMessage>,
}

/// Counters for one Claude Code project log, as of `offset`.
#[derive(Default)]
struct ClaudeFile {
    offset: u64,
    completed: u64,
    assistants: u64,
}

#[derive(Default)]
struct ClaudeProgress {
    files: HashMap<PathBuf, ClaudeFile>,
    /// Largest token count seen per message ID; later entries only add the difference.
    messages: HashMap<String, u64>,
    tokens: u64,
    latest: Option<i64>,
}

fn collect_claude(
    progress: &mut ClaudeProgress,
    root: &Path,
    now_ms: i64,
    deadline: Instant,
) -> Stats {
    let ClaudeProgress {
        files,
        messages,
        tokens: total_tokens,
        latest,
    } = progress;
    for path in recent_files(root, now_ms) {
        let file = files.entry(path.clone()).or_default();
        let mut tracker = Stats {
            latest: *latest,
            ..Stats::default()
        };
        file.offset = read_new_lines(&path, file.offset, deadline, |event: ClaudeEvent| {
            let duration =
                event.kind == "system" && event.subtype.as_deref() == Some("turn_duration");
            if (!duration && event.kind != "assistant")
                || !tracker.record_today(&event.timestamp, now_ms)
            {
                return;
            }
            if duration {
                file.completed += 1;
                return;
            }
            let Some(message) = event.message else { return };
            let usage = message.usage.unwrap_or_default();
            let tokens = usage
                .input_tokens
                .saturating_add(usage.output_tokens)
                .saturating_add(usage.cache_read_input_tokens)
                .saturating_add(usage.cache_creation_input_tokens);
            let previous = message.id.filter(|id| !id.is_empty()).and_then(|id| {
                let maximum = tokens.max(messages.get(&id).copied().unwrap_or_default());
                messages.insert(id, maximum)
            });
            file.assistants += u64::from(previous.is_none());
            *total_tokens =
                total_tokens.saturating_add(tokens.saturating_sub(previous.unwrap_or_default()));
        });
        *latest = tracker.latest;
    }
    Stats {
        tokens: *total_tokens,
        turns: files
            .values()
            .map(|file| {
                if file.completed > 0 {
                    file.completed
                } else {
                    file.assistants
                }
            })
            .sum(),
        latest: *latest,
    }
}

/// Where each log was read up to today. Lives as long as the plugin instance;
/// a new day starts over, and so does a reload.
#[derive(Default)]
struct Progress {
    day: Option<NaiveDate>,
    codex: CodexProgress,
    claude: ClaudeProgress,
}

static PROGRESS: Mutex<Option<Progress>> = Mutex::new(None);

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct WhaleConfig {
    active_pic_group: Option<String>,
    pic_group: Option<String>,
    widget: Option<Widget>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Widget {
    pic_group: Option<String>,
    group: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct MagpieConfig {
    port: Option<u16>,
    usage_sources: HashMap<String, SourceConfig>,
}

#[derive(Deserialize)]
struct SourceConfig {
    enabled: Option<bool>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum HookTokens {
    Total(u64),
    Breakdown(Usage),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HookEvent {
    source: Option<String>,
    at: Option<Timestamp>,
    timestamp: Option<Timestamp>,
    completed_at: Option<Timestamp>,
    created_at: Option<Timestamp>,
    timestamp_ms: Option<Timestamp>,
    ts: Option<Timestamp>,
    completed: Option<bool>,
    status: Option<String>,
    kind: Option<String>,
    tokens: Option<HookTokens>,
    usage: Option<HookTokens>,
    #[serde(alias = "total_tokens", alias = "total")]
    total_tokens: Option<u64>,
    #[serde(alias = "input_tokens", alias = "input")]
    input_tokens: Option<u64>,
    #[serde(alias = "output_tokens", alias = "output")]
    output_tokens: Option<u64>,
}

#[derive(Default)]
struct Activity {
    sources: BTreeMap<&'static str, Stats>,
    character: Option<&'static str>,
    port: Option<u16>,
}

fn collect_whale(root: &Path, now_ms: i64) -> Activity {
    let mut activity = Activity::default();
    if !readable_directory(root) {
        return activity;
    }
    let magpie = read_json::<MagpieConfig>(&root.join("magpie.json")).unwrap_or_default();
    activity.port = magpie.port.filter(|port| *port > 0);
    let config = read_json::<WhaleConfig>(&root.join("config.json")).unwrap_or_default();
    activity.character = [
        config.active_pic_group.as_deref(),
        config.pic_group.as_deref(),
        config
            .widget
            .as_ref()
            .and_then(|widget| widget.pic_group.as_deref()),
        config
            .widget
            .as_ref()
            .and_then(|widget| widget.group.as_deref()),
    ]
    .into_iter()
    .flatten()
    .find_map(detect_character_from_group_name);

    let enabled = |source: &str| {
        magpie
            .usage_sources
            .get(source)
            .and_then(|entry| entry.enabled)
            != Some(false)
    };
    let mut add = |source: &str, event: HookEvent| {
        let Some(&(id, _)) = SOURCES.iter().find(|(id, _)| *id == source && enabled(id)) else {
            return;
        };
        let Some(time) = event
            .at
            .or(event.timestamp)
            .or(event.completed_at)
            .or(event.created_at)
            .or(event.timestamp_ms)
            .or(event.ts)
        else {
            return;
        };
        let stats = activity.sources.entry(id).or_default();
        if !stats.record_today(&time, now_ms) {
            return;
        }
        let completed = event.completed != Some(false)
            && !matches!(
                event.status.or(event.kind).as_deref(),
                Some(
                    "started"
                        | "running"
                        | "failed"
                        | "error"
                        | "cancelled"
                        | "canceled"
                        | "task_started"
                )
            );
        let tokens = match event.tokens.or(event.usage) {
            Some(HookTokens::Total(total)) => total,
            Some(HookTokens::Breakdown(usage)) if usage.total_tokens > 0 => usage.total_tokens,
            Some(HookTokens::Breakdown(usage)) => usage
                .input_tokens
                .saturating_add(usage.output_tokens)
                .saturating_add(usage.cached_input_tokens)
                .saturating_add(usage.reasoning_output_tokens),
            None => event.total_tokens.unwrap_or_else(|| {
                event
                    .input_tokens
                    .unwrap_or_default()
                    .saturating_add(event.output_tokens.unwrap_or_default())
            }),
        };
        stats.tokens = stats.tokens.saturating_add(tokens);
        stats.turns += u64::from(completed);
    };
    let hooks = root.join("usage-events");
    if readable_directory(&hooks) {
        for source in ["cursor", "trae"] {
            let folder = hooks.join(source);
            if !enabled(source) || !readable_directory(&folder) {
                continue;
            }
            if let Ok(entries) = fs::read_dir(folder) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.extension().is_some_and(|ext| ext == "json") {
                        if let Some(event) = read_json(&path) {
                            add(source, event);
                        }
                    }
                }
            }
        }
    }
    read_lines(
        &root.join("usage-audit.jsonl"),
        512 * 1024,
        |mut event: HookEvent| {
            if let Some(source) = event.source.take() {
                add(&source, event);
            }
        },
    );
    activity
}

#[derive(Default)]
struct MagpieStatus {
    online: bool,
    low_quota: bool,
}

fn low_quota(value: &Value) -> bool {
    if value["enabled"] == false || value["active"] == false {
        return false;
    }
    let total = value["total"]
        .as_f64()
        .filter(|total| *total > 0.0)
        .unwrap_or(1.0);
    ["lowQuota", "low", "exhausted"]
        .iter()
        .any(|key| value[*key] == true)
        || ["remainingPercent", "remaining_percent"]
            .iter()
            .any(|key| value[*key].as_f64().is_some_and(|percent| percent <= 10.0))
        || value["remainingFraction"]
            .as_f64()
            .is_some_and(|fraction| fraction <= 0.1)
        || value["remaining"]
            .as_f64()
            .is_some_and(|remaining| remaining <= total * 0.1)
        || value.get("quota").is_some_and(low_quota)
        || ["providers", "quotas"].iter().any(|key| {
            value[*key]
                .as_object()
                .is_some_and(|map| map.values().any(low_quota))
                || value[*key]
                    .as_array()
                    .is_some_and(|items| items.iter().any(low_quota))
        })
        || value
            .as_array()
            .is_some_and(|items| items.iter().any(low_quota))
}

fn probe_magpie(port: u16) -> Option<MagpieStatus> {
    if port == 0 {
        return None;
    }
    // Goes through the host's HTTP client; plugin.yaml allows only 127.0.0.1.
    let request = HttpRequest::new(format!("http://127.0.0.1:{port}/v1/magpie/quotas"));
    let response = http::request::<String>(&request, None).ok()?;
    if !(200..300).contains(&response.status_code()) {
        return None;
    }
    let quotas: Value = serde_json::from_slice(&response.body()).ok()?;
    let data = quotas.get("data").unwrap_or(&quotas);
    if !data.is_object() && !data.is_array() {
        return None;
    }
    Some(MagpieStatus {
        online: true,
        low_quota: low_quota(data),
    })
}

fn format_overlay(
    config: &AiAgentBridgeConfig,
    locale: BackendLocale,
    activity: Activity,
    magpie: MagpieStatus,
    now_ms: i64,
) -> AiAgentOverlay {
    let cutoff = now_ms - i64::from(config.active_window_minutes.clamp(1, 120)) * 60_000;
    let mut active_sources = Vec::new();
    let mut tokens = 0u64;
    let mut turns = 0u64;
    let mut dominant = None;
    for (source, stats) in activity.sources {
        tokens = tokens.saturating_add(stats.tokens);
        turns = turns.saturating_add(stats.turns);
        if stats.latest.is_some_and(|time| time >= cutoff) {
            active_sources.push(source.to_owned());
            if dominant.is_none_or(|(_, maximum)| stats.tokens > maximum) {
                dominant = Some((source, stats.tokens));
            }
        }
    }
    let auto = activity.character.unwrap_or(match dominant {
        Some(("claude", _)) => "claude",
        Some(("codex", _)) => "gpt",
        _ => "whale",
    });
    let (character, zh, en) = PERSONAS
        .iter()
        .find(|(id, _, _)| *id == config.character)
        .or_else(|| PERSONAS.iter().find(|(id, _, _)| *id == auto))
        .copied()
        .unwrap_or(PERSONAS[0]);
    let mood = if magpie.low_quota {
        "exhausted"
    } else if active_sources.is_empty() {
        "idle"
    } else if tokens >= config.feast_threshold_tokens {
        "feasting"
    } else {
        "working"
    };
    let bowls = ((turns / 3) + u64::from(turns > 0)).min(10) as u8;
    let is_en = locale.is_en();
    let owner = scrub_sensitive_text(&config.owner_label, 32);
    let owner = if !owner.is_empty() {
        owner.as_str()
    } else if is_en {
        "you"
    } else {
        "主人"
    };
    let process_name = match (is_en, mood) {
        (true, "idle") => format!("{en} · Napping by the desk"),
        (true, "exhausted") => format!("{en} · Running on crumbs"),
        (true, "feasting") => format!("{en} · Devouring tokens for {owner}"),
        (true, _) => format!("{en} · Coding for {owner}"),
        (false, "idle") => format!("{zh} · 桌边打盹中"),
        (false, "exhausted") => format!("{zh} · 余粮告急，等投喂"),
        (false, "feasting") => format!("{zh} · 替{owner}狂炫白饭中"),
        (false, _) => format!("{zh} · 替{owner}敲代码中"),
    };
    let labels = SOURCES
        .iter()
        .filter(|(id, _)| active_sources.iter().any(|source| source == id))
        .map(|(_, label)| *label)
        .collect::<Vec<_>>()
        .join("+");
    let count = format_token_count(tokens, &config.token_granularity, is_en);
    let process_title = match (is_en, labels.is_empty()) {
        (true, true) => format!("Agents resting · {count} today"),
        (true, false) => format!("{bowls} bowls stacked · {count} today · {labels} on duty"),
        (false, true) => format!("暂无Agent开工 · 今日累计 {count}"),
        (false, false) => format!("头顶{bowls}只铁盆 · 今日已干饭 {count} · {labels}协作中"),
    };
    let preview = AiAgentStatusPreview {
        enabled: config.enabled,
        active: !active_sources.is_empty() || magpie.low_quota,
        character: character.into(),
        mood: mood.into(),
        active_sources,
        today_tokens: display_tokens(tokens, &config.token_granularity),
        today_turns: turns,
        bowls_stacked: bowls,
        magpie_online: magpie.online,
        process_name,
        process_title,
    };
    let metadata_value = json!({
        "character": character,
        "mood": mood,
        "activeSources": preview.active_sources,
        "todayTokens": preview.today_tokens,
        "todayTurns": turns,
        "bowlsStacked": bowls,
        "magpieOnline": magpie.online,
        "sanitized": true,
    });
    let mood_label = match (is_en, mood) {
        (true, "idle") => "napping",
        (true, "exhausted") => "low on quota",
        (true, "feasting") => "feasting",
        (true, _) => "working",
        (false, "idle") => "打盹中",
        (false, "exhausted") => "余粮告急",
        (false, "feasting") => "狂炫中",
        (false, _) => "工作中",
    };
    let sources = labels.replace('+', " + ");
    let detail = match (is_en, sources.is_empty()) {
        (true, true) => format!("{count} today, {turns} turns"),
        (true, false) => format!("{count} today, {turns} turns, {sources}"),
        (false, true) => format!("今日 {count}，{turns} 轮"),
        (false, false) => format!("今日 {count}，{turns} 轮，{sources}"),
    };
    let display = json!({
        "card": "agent",
        "rows": [{ "icon": "bot", "text": format!("{} {mood_label}", if is_en { en } else { zh }), "detail": detail }],
    });
    AiAgentOverlay {
        preview,
        metadata_value,
        display,
    }
}

/// Mount points from `allowed_paths` in plugin.yaml. A folder that does not
/// exist on this machine is not mounted, and reading it finds nothing.
const WHALE_DIR: &str = "/whale";
const CODEX_SESSIONS_DIR: &str = "/codex/sessions";
const CLAUDE_PROJECTS_DIR: &str = "/claude/projects";

pub fn collect_ai_agent_overlay(
    settings: &AiAgentBridgeConfig,
    locale: BackendLocale,
) -> AiAgentOverlay {
    let now_ms = crate::config::now_millis();
    let deadline = Instant::now() + READ_BUDGET;
    let mut slot = PROGRESS.lock().unwrap();
    let today = local_day(now_ms);
    if slot.as_ref().is_none_or(|progress| progress.day != today) {
        *slot = Some(Progress {
            day: today,
            ..Progress::default()
        });
    }
    let progress = slot.as_mut().expect("progress set above");
    let mut activity = collect_whale(Path::new(WHALE_DIR), now_ms);
    for (source, stats) in [
        (
            "codex",
            collect_codex(
                &mut progress.codex,
                Path::new(CODEX_SESSIONS_DIR),
                now_ms,
                deadline,
            ),
        ),
        (
            "claude",
            collect_claude(
                &mut progress.claude,
                Path::new(CLAUDE_PROJECTS_DIR),
                now_ms,
                deadline,
            ),
        ),
    ] {
        let totals = activity.sources.entry(source).or_default();
        totals.tokens = totals.tokens.saturating_add(stats.tokens);
        totals.turns = totals.turns.saturating_add(stats.turns);
        totals.latest = totals.latest.max(stats.latest);
    }
    let port = if settings.magpie_port == AiAgentBridgeConfig::default().magpie_port {
        activity.port.unwrap_or(settings.magpie_port)
    } else {
        settings.magpie_port
    };
    let magpie = if settings.enable_magpie_probe {
        probe_magpie(port)
    } else {
        None
    };
    format_overlay(
        settings,
        locale,
        activity,
        magpie.unwrap_or_default(),
        now_ms,
    )
}
