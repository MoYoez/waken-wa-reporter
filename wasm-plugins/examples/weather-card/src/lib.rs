//! Weather card: fetches the current weather for a configured place from
//! Open-Meteo (the only host this plugin may reach) and shows it as a plugin card.
//! The result is cached, so the API is called at most once per refresh interval;
//! when a fetch fails, the last card stays (a weather outage must not stop reports).

use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use extism_pdk::*;
use serde_json::{json, Value};

const PLUGIN_ID: &str = "weather-card";
const API: &str = "https://api.open-meteo.com/v1/forecast";

/// When the cached card was fetched, and the card itself.
static CACHE: Mutex<Option<(u64, Value)>> = Mutex::new(None);

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or_default()
}

fn setting(key: &str) -> Result<String, Error> {
    Ok(config::get(key)?.unwrap_or_default())
}

/// WMO weather code to an icon from the site's whitelist and a short label.
fn describe(code: u64, en: bool) -> (&'static str, &'static str) {
    let (icon, zh, english) = match code {
        0 => ("sun", "晴", "Clear"),
        1 | 2 => ("sun", "多云", "Partly cloudy"),
        3 => ("cloud", "阴", "Overcast"),
        45 | 48 => ("cloud", "雾", "Fog"),
        51..=57 => ("cloud", "毛毛雨", "Drizzle"),
        61..=67 | 80..=82 => ("cloud", "雨", "Rain"),
        71..=77 | 85 | 86 => ("cloud", "雪", "Snow"),
        95..=99 => ("zap", "雷雨", "Thunderstorm"),
        _ => ("cloud", "天气未知", "Unknown"),
    };
    (icon, if en { english } else { zh })
}

/// Rounds to whole numbers; adding 0.0 turns -0 into 0.
fn whole(value: &Value) -> f64 {
    value.as_f64().unwrap_or_default().round() + 0.0
}

fn fetch_card() -> Result<Value, Error> {
    let en = setting("waken.locale")? == "en-US";
    let city = setting("city")?;
    let url = format!(
        "{API}?latitude={}&longitude={}&current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,wind_speed_10m",
        setting("latitude")?.trim(),
        setting("longitude")?.trim(),
    );
    let response = http::request::<()>(&HttpRequest::new(url), None)?;
    if response.status_code() != 200 {
        return Err(Error::msg(format!(
            "Open-Meteo answered {}",
            response.status_code()
        )));
    }
    let body: Value = response.json()?;
    let current = &body["current"];
    let (icon, label) = describe(current["weather_code"].as_u64().unwrap_or(u64::MAX), en);
    let temperature = whole(&current["temperature_2m"]);
    let feels = whole(&current["apparent_temperature"]);
    let humidity = whole(&current["relative_humidity_2m"]);
    let wind = whole(&current["wind_speed_10m"]);
    let text = format!("{city} {label} {temperature}°C").trim().to_string();
    let detail = if en {
        format!("Feels {feels}°C, humidity {humidity}%, wind {wind} km/h")
    } else {
        format!("体感 {feels}°C，湿度 {humidity}%，风速 {wind} km/h")
    };
    Ok(json!({
        "display": { "card": "weather", "rows": [{ "icon": icon, "text": text, "detail": detail }] },
        "temperature": temperature,
        "weatherCode": current["weather_code"],
    }))
}

#[plugin_fn]
pub fn metadata(Json(sample): Json<Value>) -> FnResult<Json<Value>> {
    if !sample["server"]["pluginDisplay"].is_object() {
        return Ok(Json(Value::Null));
    }
    let refresh = setting("refresh_minutes")?
        .parse::<u64>()
        .unwrap_or(15)
        .max(5)
        * 60;
    let mut cache = CACHE.lock().unwrap();
    if cache
        .as_ref()
        .is_none_or(|(at, _)| now().saturating_sub(*at) >= refresh)
    {
        let previous = cache.take().map(|(_, card)| card).unwrap_or(Value::Null);
        *cache = Some((now(), fetch_card().unwrap_or(previous)));
    }
    let card = cache
        .as_ref()
        .map(|(_, card)| card.clone())
        .unwrap_or(Value::Null);
    Ok(Json(if card.is_null() {
        Value::Null
    } else {
        json!({ "plugins": { PLUGIN_ID: card } })
    }))
}
