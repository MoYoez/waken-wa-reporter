//! Desktop updater with selectable Stable and Nightly release channels.
//! Nothing is downloaded or installed until the user asks for it.

use serde::Serialize;
use tauri::{AppHandle, Url};
use tauri_plugin_updater::UpdaterExt;

use crate::models::UpdateChannel;

const STABLE_UPDATE_ENDPOINT: &str =
    "https://github.com/Waken-Wa/waken-wa-reporter/releases/latest/download/latest.json";
const NIGHTLY_UPDATE_ENDPOINT: &str =
    "https://github.com/Waken-Wa/waken-wa-reporter/releases/download/nightly/latest.json";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AvailableUpdateInfo {
    pub available: bool,
    pub channel: UpdateChannel,
    pub version: Option<String>,
    pub notes: Option<String>,
    pub pub_date: Option<String>,
}

fn endpoint_for(channel: UpdateChannel) -> &'static str {
    match channel {
        UpdateChannel::Stable => STABLE_UPDATE_ENDPOINT,
        UpdateChannel::Nightly => NIGHTLY_UPDATE_ENDPOINT,
    }
}

fn build_updater(
    app: &AppHandle,
    channel: UpdateChannel,
) -> Result<tauri_plugin_updater::Updater, String> {
    let endpoint = Url::parse(endpoint_for(channel)).map_err(|error| error.to_string())?;
    app.updater_builder()
        .endpoints(vec![endpoint])
        .map_err(|error| error.to_string())?
        .version_comparator(move |current, remote| match channel {
            UpdateChannel::Nightly => remote.version > current,
            UpdateChannel::Stable => {
                if current.pre.as_str().starts_with("nightly") {
                    remote.version != current
                } else {
                    remote.version > current
                }
            }
        })
        .build()
        .map_err(|error| error.to_string())
}

pub async fn check(app: &AppHandle, channel: UpdateChannel) -> Result<AvailableUpdateInfo, String> {
    let updater = build_updater(app, channel)?;
    let update = updater.check().await.map_err(|error| error.to_string())?;
    Ok(match update {
        Some(update) => AvailableUpdateInfo {
            available: true,
            channel,
            version: Some(update.version),
            notes: update.body,
            pub_date: update.date.map(|date| date.to_string()),
        },
        None => AvailableUpdateInfo {
            available: false,
            channel,
            version: None,
            notes: None,
            pub_date: None,
        },
    })
}

pub async fn install(app: &AppHandle, channel: UpdateChannel) -> Result<Option<String>, String> {
    let updater = build_updater(app, channel)?;
    let Some(update) = updater.check().await.map_err(|error| error.to_string())? else {
        return Ok(None);
    };
    let version = update.version.clone();
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|error| error.to_string())?;
    Ok(Some(version))
}
