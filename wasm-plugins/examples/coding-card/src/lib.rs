//! Coding card: while an editor is in front, shows the language and project as a
//! plugin card, with today's coding time counted in plugin memory.
//!
//! - `transform` reads the window title, keeps what it found for `metadata`, and
//!   (by default) reports only "project - editor" so the file name stays local
//! - `metadata` attaches the card when the site declares plugin display support

use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use extism_pdk::*;
use serde_json::{json, Value};

const PLUGIN_ID: &str = "coding-card";
/// A gap longer than this between samples is not counted as coding time.
const MAX_GAP_SECS: u64 = 60;

const EDITORS: [(&str, &str); 9] = [
    ("code", "VS Code"),
    ("cursor", "Cursor"),
    ("windsurf", "Windsurf"),
    ("zed", "Zed"),
    ("idea64", "IntelliJ IDEA"),
    ("pycharm64", "PyCharm"),
    ("webstorm64", "WebStorm"),
    ("rustrover64", "RustRover"),
    ("goland64", "GoLand"),
];

const LANGUAGES: [(&str, &str); 26] = [
    ("rs", "Rust"),
    ("ts", "TypeScript"),
    ("tsx", "TypeScript"),
    ("js", "JavaScript"),
    ("jsx", "JavaScript"),
    ("vue", "Vue"),
    ("py", "Python"),
    ("go", "Go"),
    ("java", "Java"),
    ("kt", "Kotlin"),
    ("swift", "Swift"),
    ("c", "C"),
    ("cpp", "C++"),
    ("cs", "C#"),
    ("rb", "Ruby"),
    ("php", "PHP"),
    ("zig", "Zig"),
    ("lua", "Lua"),
    ("sh", "Shell"),
    ("sql", "SQL"),
    ("md", "Markdown"),
    ("css", "CSS"),
    ("html", "HTML"),
    ("json", "JSON"),
    ("yaml", "YAML"),
    ("toml", "TOML"),
];

struct Today {
    day: u64,
    seconds: u64,
    last: Option<u64>,
}

/// What `transform` found in the editor's title: editor, language and project.
struct Editing {
    editor: &'static str,
    language: Option<&'static str>,
    project: Option<String>,
}

static EDITING: Mutex<Option<Editing>> = Mutex::new(None);

static TODAY: Mutex<Today> = Mutex::new(Today {
    day: 0,
    seconds: 0,
    last: None,
});

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or_default()
}

fn editor(process: &str) -> Option<&'static str> {
    let name = process.to_lowercase();
    let name = name.trim_end_matches(".exe");
    EDITORS
        .iter()
        .find(|(id, _)| *id == name)
        .map(|(_, label)| *label)
}

/// VS Code: "● main.rs - project - Visual Studio Code"; JetBrains: "project – main.rs".
fn file_and_project(title: &str) -> (Option<String>, Option<String>) {
    let normalized = title.replace('\u{2013}', "-");
    let parts: Vec<&str> = normalized
        .split(" - ")
        .map(|part| part.trim_start_matches('●').trim())
        .filter(|part| !part.is_empty())
        .collect();
    let file = parts
        .iter()
        .position(|part| part.contains('.') && !part.contains(' '));
    let (file, project) = match file {
        Some(0) => (parts.first(), parts.get(1)),
        Some(index) => (parts.get(index), parts.first()),
        None => (None, parts.first()),
    };
    (
        file.map(|part| part.to_string()),
        project.map(|part| part.to_string()),
    )
}

fn language(file: &str) -> Option<&'static str> {
    let extension = file.rsplit_once('.')?.1.to_lowercase();
    LANGUAGES
        .iter()
        .find(|(ext, _)| *ext == extension)
        .map(|(_, label)| *label)
}

/// Adds the time since the last sample (capped) and returns today's minutes.
fn count_minutes(coding: bool) -> u64 {
    let mut today = TODAY.lock().unwrap();
    let now = now();
    if today.day != now / 86_400 {
        *today = Today {
            day: now / 86_400,
            seconds: 0,
            last: None,
        };
    }
    if let (true, Some(last)) = (coding, today.last) {
        today.seconds += now.saturating_sub(last).min(MAX_GAP_SECS);
    }
    today.last = coding.then_some(now);
    today.seconds / 60
}

fn duration(minutes: u64, en: bool) -> String {
    match (en, minutes / 60, minutes % 60) {
        (true, 0, m) => format!("{m}m today"),
        (true, h, m) => format!("{h}h {m}m today"),
        (false, 0, m) => format!("今日 {m} 分钟"),
        (false, h, m) => format!("今日 {h} 小时 {m} 分"),
    }
}

fn setting_on(key: &str) -> Result<bool, Error> {
    Ok(config::get(key)?.as_deref() != Some("false"))
}

#[plugin_fn]
pub fn transform(Json(sample): Json<Value>) -> FnResult<Json<Value>> {
    let editing = editor(sample["process_name"].as_str().unwrap_or_default()).map(|editor| {
        let (file, project) =
            file_and_project(sample["process_title"].as_str().unwrap_or_default());
        Editing {
            editor,
            language: file.as_deref().and_then(language),
            project,
        }
    });
    let title = match &editing {
        Some(editing) if setting_on("hide_file_name")? => Some(match &editing.project {
            Some(project) => format!("{project} - {}", editing.editor),
            None => editing.editor.to_string(),
        }),
        _ => None,
    };
    *EDITING.lock().unwrap() = editing;
    Ok(Json(match title {
        Some(title) => json!({ "process_title": title }),
        None => Value::Null,
    }))
}

#[plugin_fn]
pub fn metadata(Json(sample): Json<Value>) -> FnResult<Json<Value>> {
    let editing = EDITING.lock().unwrap();
    let minutes = count_minutes(editing.is_some());
    let Some(Editing {
        editor,
        language,
        project,
    }) = editing.as_ref()
    else {
        return Ok(Json(Value::Null));
    };
    if !sample["server"]["pluginDisplay"].is_object() {
        return Ok(Json(Value::Null));
    }
    let en = config::get("waken.locale")?.as_deref() == Some("en-US");
    let text = match (en, language) {
        (true, Some(language)) => format!("Writing {language}"),
        (false, Some(language)) => format!("正在写 {language}"),
        (true, None) => format!("Coding in {editor}"),
        (false, None) => format!("在 {editor} 里写代码"),
    };
    let time = duration(minutes, en);
    let detail = match project {
        Some(project) if setting_on("show_project")? && en => format!("{project}, {time}"),
        Some(project) if setting_on("show_project")? => format!("{project}，{time}"),
        _ => time,
    };
    Ok(Json(json!({
        "plugins": {
            PLUGIN_ID: {
                "display": { "card": "coding", "rows": [{ "icon": "code", "text": text, "detail": detail }] },
                "language": language,
                "todayMinutes": minutes,
            }
        }
    })))
}
