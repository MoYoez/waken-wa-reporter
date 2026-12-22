<div align="right">
  <span>[<a href="./README_EN.md">English</a>]</span>
  <span>[<a href="./README.md">简体中文</a>]</span>
</div>

# Official plugins

Official WASM plugins for Waken-Wa Reporter. They are released separately on [Releases](https://github.com/Waken-Wa/waken-wa-reporter/releases) and installed under **Settings → Extensions → Plugins**. See [`docs/plugins.en.md`](../docs/plugins.en.md) for how plugins, permissions, and development work.

| Plugin | File | What it does |
| --- | --- | --- |
| AI agent status | `ai-agent-status-<version>.zip` | Counts local usage of Claude Code, Codex, and Whale, and reports it as your status while an AI tool is active |
| Discord status | `discord-status-<version>.zip` | After each accepted report, shows the current app and window title as your Discord status |

## AI agent status

Reads local logs to count usage; conversations and keys are never read.

- Counts today's usage every 10 seconds; when an AI tool was used within the active window, the AI status replaces the foreground status (can be turned off)
- Adds `metadata.aiAgent` to reports: persona, mood, active sources, today's tokens (per the token precision setting), and turns
- Large logs are read in batches of about 1.2 seconds per call. Right after enabling, usage catches up within a minute or so; after that each call reads only new lines
- **Status preview** in the plugin settings shows the status the plugin computes, live, through the IPC Bridge

**Permissions**

| Permission | Used for |
| --- | --- |
| Network access: `127.0.0.1` | Reading the remaining quota from the local Magpie service |
| File access | Reading `${CODEX_HOME:-~/.codex}`, `${CLAUDE_CONFIG_DIR:-~/.claude}`, and the Whale data folder from settings (read only) |
| Runs UI scripts | The status preview in settings |
| Changes reports | Replacing the foreground status while active, and adding `aiAgent` |

**Settings**: replace foreground status while active, nickname, persona, token precision, active window, feasting threshold, Magpie quota probe and port, Whale data folder.

## Discord status

Needs Discord desktop running and an app created in the [Discord Developer Portal](https://discord.com/developers/applications).

- Updates after each accepted report: the first line is the app, the second the window title; with **Show window title** off, it shows the song that is playing
- The timer restarts when what is shown changes
- Connects to Discord's local pipe (`discord-ipc-0` … `discord-ipc-9`) through the IPC Bridge and reconnects on the next report after Discord restarts
- The connection closes when the client exits or the plugin is turned off, and Discord clears the status

**Permissions**

| Permission | Used for |
| --- | --- |
| Local programs: `discord-ipc-*` | Talking to Discord desktop |
| Reads reports | Getting the app, title, and media of each report |

**Settings**: Application ID, show window title.

## Example plugins: site cards

The three plugins in [`examples/`](examples/) show how to put your own card on a Waken-Wa site (`metadata.plugins.<plugin id>.display`; see [`docs/plugins.en.md`](../docs/plugins.en.md#showing-up-on-the-site)). They are not published with releases; build them when you need them. A card shows once the site supports plugin cards and the owner registers the plugin on the admin Plugin cards tab, where each card can get its own CSS.

| Plugin | Capabilities used | Card |
| --- | --- | --- |
| [Coding card](examples/coding-card) `coding-card` | `transform` rewrites the window title, `metadata` attaches the card, plugin memory counts today's time | The language, project and today's coding time; by default the reported title becomes "project - editor", so file names stay on this machine |
| [Meeting card](examples/meeting-card) `meeting-card` | `force_rewrite` + `transform` rewrites the status, `metadata` attaches the card | While Zoom, Teams, Tencent Meeting and the like are in front, the status becomes "In a meeting" without the meeting title, and the rewrite is independent of the reporter's ordinary reporting switches |
| [Weather card](examples/weather-card) `weather-card` | Network access through `allowed_hosts`, cached results | The current weather for the configured place (Open-Meteo); a failed fetch keeps the last card and never blocks reports |

All three send a card only when `server.pluginDisplay` is present, so older sites are unaffected. After building, put `plugin.yaml` and `target/wasm32-wasip1/release/<name>.wasm` (renamed to `plugin.wasm`) in one folder, then under Settings → Extensions → Plugins click **Open plugin folder**, drop the folder in, and turn the plugin on in the list to confirm its permissions; or zip the folder contents and install the zip with the file button.

## Building

Requires Rust and the `wasm32-wasip1` target:

```bash
rustup target add wasm32-wasip1
bash package.sh
```

Output goes to `dist/`: one folder per plugin (drop it into the plugin folder) and one zip (for installing and releasing).
