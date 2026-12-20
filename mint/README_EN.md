<div align="right">
  <span>[<a href="./README_EN.md">English</a>]</span>
  <span>[<a href="./README.md">简体中文</a>]</span>
</div>

# mint

A small Zig watchdog that registers a program as a system service and keeps it running in the logged-in user's session.

It does not need Rust or the client and can be installed on its own. It is set up for Waken-Wa Reporter, but it can keep any program running.

| Platform | Registered as | Program runs in |
| --- | --- | --- |
| Windows | System service (LocalSystem, auto start) | The logged-in user's session |
| Linux | systemd user unit (`graphical-session.target`) | The user session |
| macOS | launchd LaunchAgent | The user session |

- Failed exit: restarts after `restart_delay_ms`
- Clean exit (for example quitting from the tray): stays stopped until the next login
- On Windows, a program that is already running is adopted instead of started twice

## Install

### 1. Download

Download the package for your platform from [Releases](https://github.com/MoYoez/waken-wa-reporter/releases):

| Platform | File |
| --- | --- |
| Windows x64 / ARM64 | `mint-<version>-x86_64-windows.zip` / `mint-<version>-aarch64-windows.zip` |
| Linux x64 / ARM64 | `mint-<version>-x86_64-linux.tar.gz` / `mint-<version>-aarch64-linux.tar.gz` |
| macOS Intel / Apple silicon | `mint-<version>-x86_64-macos.tar.gz` / `mint-<version>-aarch64-macos.tar.gz` |

Each package contains only `mint` (`mint.exe` on Windows), `mint.example.yaml`, and the docs.

### 2. Pick a permanent folder and write the config

Extract to a folder you will keep. The service remembers the paths of mint and `mint.yaml`; reinstall after moving them.

Copy `mint.example.yaml` to `mint.yaml` in the same folder and point it at the program to keep running:

```yaml
name: waken-wa-reporter
command: 'C:/Program Files/Waken-Wa-Reporter Client/waken-wa-Reporter.exe'
args:
  - --from-autostart
restart_delay_ms: 3000
```

| Field | Meaning |
| --- | --- |
| `name` | Service name: the Windows service, systemd unit, or launchd label |
| `command` | Program to keep running, as an absolute path or relative to `mint.yaml` |
| `args` | Launch arguments, optional |
| `restart_delay_ms` | Milliseconds to wait before restarting after a failed exit |

Only this flat format is supported: `key: value`, `- item` entries under `args`, and `#` comments. Use single quotes or forward slashes for Windows paths.

### 3. Register the service

**Windows** (PowerShell as administrator):

```powershell
cd C:\Tools\mint
.\mint.exe install
.\mint.exe status
```

**Linux** (as your user, no sudo; needs a systemd user session, which GNOME and KDE provide):

```bash
cd ~/.local/opt/mint
chmod +x mint
./mint install
./mint status
```

**macOS**:

```bash
cd ~/Applications/mint
xattr -c mint   # needed when downloaded with a browser, clears the quarantine flag
./mint install
./mint status
```

`status` prints `running`, `stopped`, or `not-installed`. If the config is not next to mint, add `--config <path>`.

### 4. Uninstall

```bash
mint uninstall
```

Windows needs administrator rights. Uninstalling removes the service but leaves a running program open.

## With the client

The client ships mint: turn it on under **Settings → General → Background service**, and the Windows installer offers it at the end of setup. If you enabled it there, do not install it again on its own with the same `name`.

mint starts the full client in your login session, so [plugins](../docs/plugins.en.md) run as usual: the plugin folder, environment variables, and local programs (such as Discord) are the same as when you open the client yourself.

## Build from source

Requires Zig 0.17.1:

```bash
zig build -Doptimize=ReleaseSmall                          # native target
zig build -Dtarget=x86_64-linux -Doptimize=ReleaseSmall    # cross-compile
zig build test
```

Output goes to `zig-out/bin/`. Copy it to `src-tauri/resources/mint/` before bundling the client; CI does this automatically.
