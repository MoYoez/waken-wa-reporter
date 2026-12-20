//! Bridges the bundled `mint` watchdog, which keeps the client running as an
//! OS service (SCM service, systemd user unit, or launchd agent).

use std::path::PathBuf;
use std::process::{Command, Output};

use tauri::path::BaseDirectory;
use tauri::{AppHandle, Manager};

use crate::models::ApiResult;
use crate::AUTOSTART_ARG;

const SERVICE_NAME: &str = "waken-wa-reporter";
const RESTART_DELAY_MS: u32 = 3000;
const CONFIG_FILE: &str = "mint.yaml";
const NOT_INSTALLED: &str = "not-installed";

fn mint_path(app: &AppHandle) -> Result<PathBuf, String> {
    let name = if cfg!(windows) { "mint.exe" } else { "mint" };
    app.path()
        .resolve(format!("resources/mint/{name}"), BaseDirectory::Resource)
        .map_err(|error| error.to_string())
}

/// The NSIS installer writes `mint.yaml` next to the executable; the client
/// writes it to the app config directory.
fn existing_config(app: &AppHandle) -> Result<Option<PathBuf>, String> {
    let installer_config = std::env::current_exe()
        .map_err(|error| error.to_string())?
        .with_file_name(CONFIG_FILE);
    let client_config = client_config_path(app)?;
    Ok([installer_config, client_config]
        .into_iter()
        .find(|path| path.exists()))
}

fn client_config_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app
        .path()
        .app_config_dir()
        .map_err(|error| error.to_string())?
        .join(CONFIG_FILE))
}

fn write_client_config(app: &AppHandle) -> Result<PathBuf, String> {
    // AppImage mounts move on every launch; APPIMAGE points at the stable file.
    let command = match std::env::var("APPIMAGE") {
        Ok(appimage) => appimage,
        Err(_) => std::env::current_exe()
            .map_err(|error| error.to_string())?
            .display()
            .to_string(),
    };
    let yaml = format!(
        "# mint run config, written by the client\nname: {SERVICE_NAME}\ncommand: '{}'\nargs:\n  - {AUTOSTART_ARG}\nrestart_delay_ms: {RESTART_DELAY_MS}\n",
        command.replace('\'', "''"),
    );
    let path = client_config_path(app)?;
    std::fs::create_dir_all(path.parent().expect("config file has a parent"))
        .map_err(|error| error.to_string())?;
    std::fs::write(&path, yaml).map_err(|error| error.to_string())?;
    Ok(path)
}

fn hidden(mut command: Command) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// Installing and removing an SCM service needs administrator rights, so
/// Windows routes those actions through a UAC prompt.
fn run_mint(app: &AppHandle, action: &str, config: &PathBuf) -> Result<Output, String> {
    let mint = mint_path(app)?;
    let output = if cfg!(windows) && action != "status" {
        let arguments = format!("{action} --config \"{}\"", config.display());
        let script = format!(
            "$p = Start-Process -FilePath '{}' -ArgumentList '{}' -Verb RunAs -WindowStyle Hidden -Wait -PassThru; exit $p.ExitCode",
            mint.display().to_string().replace('\'', "''"),
            arguments.replace('\'', "''"),
        );
        let mut command = Command::new("powershell");
        command.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
        hidden(command).output()
    } else {
        let mut command = Command::new(&mint);
        command.args([action, "--config"]).arg(config);
        hidden(command).output()
    }
    .map_err(|error| error.to_string())?;

    if output.status.success() {
        Ok(output)
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(stderr
            .lines()
            .last()
            .unwrap_or("mint failed")
            .trim()
            .to_string())
    }
}

fn status(app: &AppHandle) -> Result<String, String> {
    let Some(config) = existing_config(app)? else {
        return Ok(NOT_INSTALLED.to_string());
    };
    let output = run_mint(app, "status", &config)?;
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn set_installed(app: &AppHandle, installed: bool) -> Result<String, String> {
    if installed {
        run_mint(app, "install", &write_client_config(app)?)?;
    } else if let Some(config) = existing_config(app)? {
        run_mint(app, "uninstall", &config)?;
        std::fs::remove_file(&config).map_err(|error| error.to_string())?;
    }
    status(app)
}

fn to_api(result: Result<String, String>) -> ApiResult<String> {
    match result {
        Ok(state) => ApiResult::success(200, state),
        Err(error) => ApiResult::failure_localized(
            500,
            Some("backendErrors.serviceFailed".to_string()),
            error,
            None,
            None,
        ),
    }
}

pub fn get_status(app: AppHandle) -> ApiResult<String> {
    to_api(status(&app))
}

pub fn set_service_installed(app: AppHandle, installed: bool) -> ApiResult<String> {
    to_api(set_installed(&app, installed))
}
