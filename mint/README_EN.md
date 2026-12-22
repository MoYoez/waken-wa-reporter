<div align="center">

# mint

**A minimal Waken-Wa reporter that runs without the client**

English · [中文](./README.md)

</div>

One executable and a `mint.yaml`. mint reports the app you are using to Waken-Wa, or a fixed status on servers without a desktop. It has no UI, does not need the Waken-Wa Reporter client, and can register itself as a service that starts with the system.

## Download

Get `mint-<version>-<target>` from [Releases](https://github.com/Waken-Wa/waken-wa-reporter/releases):

| Platform | File |
| --- | --- |
| Windows x64 / ARM64 | `x86_64-windows.zip` / `aarch64-windows.zip` |
| Linux x64 / ARM64 (glibc) | `x86_64-linux-gnu.tar.gz` / `aarch64-linux-gnu.tar.gz` |
| macOS Intel / Apple silicon | `x86_64-macos.tar.gz` / `aarch64-macos.tar.gz` |

Each package contains `mint` (`mint.exe` on Windows), `mint.example.yaml` and this README.

## Quick start

1. Extract the package and copy `mint.example.yaml` to `mint.yaml` in the same folder.
2. Run `mint key` and put the output in `device_key`.
3. Create an API token in the Waken-Wa admin panel, then fill in `base_url`, `token` and `device`.
4. Run `mint run`. Once the device shows up on the site, press `Ctrl+C`.
5. Run `mint install` so mint starts with the system.

## Configuration

`mint.yaml` uses top-level `key: value` lines; `#` starts a comment. Wrap a value in single quotes if it contains `#` or leading or trailing spaces.

| Key | Meaning |
| --- | --- |
| `name` | Service name used by `install`, `uninstall` and `status` |
| `base_url` | Site address, starting with `http://` or `https://` |
| `token` | API token from the admin panel |
| `device` | Device name shown on the site |
| `device_key` | Device identifier from `mint key`; a new key means a new device |
| `device_type` | `desktop`, `tablet` or `mobile` |
| `mode` | `foreground` reports the foreground app, `static` a fixed status |
| `interval_seconds` | Seconds between samples |
| `heartbeat_seconds` | Seconds before an unchanged status is sent again; at least `interval_seconds` |
| `window_title` | `foreground` only: also report window titles, `true` or `false` |
| `status_name` | `static` only: text shown as the app name |
| `status_title` | `static` only, optional: detail line shown below it |

Every key is required except `status_title` and the keys of the other mode. mint exits with an error when the config is invalid.

## What mint reports

**`foreground`** needs a logged-in desktop session:

- **Windows**: the foreground window's program (such as `Code.exe`) and window title. A few protected system processes cannot be read; mint skips the sample while one is in front.
- **Linux**: X11 sessions and XWayland windows; needs `libX11.so.6` and `DISPLAY`. The program name comes from `/proc/<pid>/comm`, the title from `_NET_WM_NAME`. Native Wayland windows cannot be read.
- **macOS**: the app that owns the frontmost window. Window titles need the Screen Recording permission, so mint reports app names only.

**`static`** reports `status_name` and `status_title` from the config, for servers and NAS boxes.

Rules:

- mint samples every `interval_seconds`. A changed status is sent right away; an unchanged one again every `heartbeat_seconds`.
- The request matches the client: `POST /api/activity` with `push_mode` set to `realtime`.
- On `202` the device is waiting for approval in the admin panel, and mint keeps going.
- `400`, `401`, `403` or `404` means the config is wrong (address or token), and mint exits with an error.
- Network errors and other status codes are retried at the next sample.

## Running as a service

```text
mint install    register and start the service
mint uninstall  stop and remove the service
mint status     print not-installed, running or stopped
mint run        report from this terminal; Ctrl+C to quit
mint key        print a new device_key
```

All commands except `key` accept `--config <path>`; the default is `mint.yaml` next to the executable. The service stores absolute paths to mint and its config, so run `install` again after moving them.

| System | Runs as | Notes |
| --- | --- | --- |
| Windows | System service | Run `install` from an administrator terminal. In `foreground` mode the service starts `mint run` in the logged-in user's session and restarts it 10 seconds after it exits. In `static` mode the service reports directly, from boot, without a login |
| Linux | systemd user unit | Written to `~/.config/systemd/user/<name>.service`. `foreground` follows the graphical session; the desktop must import `DISPLAY` into the systemd user instance (GNOME and KDE do). `static` hangs off `default.target`; to run at boot without a login, run `loginctl enable-linger $USER` once |
| macOS | LaunchAgent | Written to `~/Library/LaunchAgents/<name>.plist`. Runs after login; logs go to `~/Library/Logs/<name>.log` |

## Building from source

Requires [Zig](https://ziglang.org/download/) 0.17.1:

```bash
zig build test
zig build -Doptimize=ReleaseSmall
```

Cross-compile with `-Dtarget=`. Linux targets need `-gnu` because mint loads libX11 through glibc at runtime, for example `-Dtarget=x86_64-linux-gnu`.
