# mint

A small Zig watchdog that keeps the Waken-Wa Reporter client running for the logged-in user.

| Platform | Registered as | Runs the client |
| --- | --- | --- |
| Windows | SCM service (LocalSystem, auto start) | In the active user session via `CreateProcessAsUserW` |
| Linux | systemd user unit (`graphical-session.target`) | Directly in the user session |
| macOS | launchd LaunchAgent | Directly in the user session |

A failed exit restarts the client after `restart_delay_ms`. A clean exit (quitting from the tray) stops supervision until the next login. If the client is already running in the session, mint attaches to it instead of starting a second copy (Windows).

## Usage

```bash
mint install   [--config <path>]   # register `mint run` with the service manager (admin on Windows)
mint uninstall [--config <path>]   # remove the registration
mint status    [--config <path>]   # print not-installed, running, or stopped
mint run       [--config <path>]   # supervise the client; started by the service manager
```

`--config` defaults to `mint.yaml` next to the executable.

## Run config

`mint.yaml` only describes what to run:

```yaml
name: waken-wa-reporter            # service / unit / agent name
command: 'C:/Program Files/Waken-Wa-Reporter Client/waken-wa-Reporter.exe'
args:
  - --from-autostart
restart_delay_ms: 3000
```

The parser accepts this flat subset of YAML: `key: value` scalars, one indented `- item` list under `args`, and `#` comments. Use single quotes or forward slashes for Windows paths. A relative `command` resolves against the config file's directory.

The client writes this file when you turn on **Settings → General → Background service**; the Windows installer writes it to the install directory when you accept the service prompt.

## Build

Requires Zig 0.17.1.

```bash
zig build -Doptimize=ReleaseSmall          # native target
zig build -Dtarget=x86_64-linux            # cross-compile
zig build test
```

Copy `zig-out/bin/mint` (or `mint.exe`) to `src-tauri/resources/mint/` before `pnpm tauri build`. CI does this on every desktop runner.
