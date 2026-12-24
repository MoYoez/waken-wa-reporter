<div align="right">
  <span>[<a href="./README_EN.md">English</a>]</span>
  <span>[<a href="./README.md">简体中文</a>]</span>
</div>

> 🌙 Quietly sync what you did today, back to yourself.

<p align="center">
  <img src="./src/assets/Logo.png" alt="Waken-Wa Reporter" width="100" height="100">
  <h2 align="center">Waken-Wa Reporter💫</h2>
  <p align="center">v1.0.1</p>
  <p align="center">
    <img alt="visitors" src="https://visitor-badge.laobi.icu/badge?page_id=Waken-Wa/waken-wa-reporter" />
    <img alt="License" src="https://img.shields.io/github/license/Waken-Wa/waken-wa-reporter" />
    <img alt="Release" src="https://img.shields.io/github/v/release/Waken-Wa/waken-wa-reporter" />
    <img alt="GitHub Actions Workflow Status" src="https://img.shields.io/github/actions/workflow/status/Waken-Wa/waken-wa-reporter/tauri-ci.yml" />
  </p>
</p>

<p align="center">
  <img src=".github/assets/preview/overview-current.png" alt="Overview" width="720">
</p>

✨ The cross-platform client for [Waken-Wa](https://github.com/MoYoez/waken-wa).

🎗️ Sync the apps you use, the music you play, and the thoughts you jot down to your Waken-Wa homepage.

> Built with `Tauri 2 + Vue 3 + Rust` for Windows, macOS, Linux, and Android.

## What can it do?

### 📡 Background sync

<p align="center">
  <img src=".github/assets/preview/logs.png" alt="Sync logs" width="620">
</p>

Captures the foreground app, window title, and now playing media, and reports them on the interval set by the performance mode. Every report shows up in **Logs** with its raw payload, so problems are easy to trace.

### ✍️ Post inspirations

<p align="center">
  <img src=".github/assets/preview/inspiration.png" alt="Inspiration" width="620">
</p>

Write in a rich text editor, attach a cover image and a snapshot of your current status, and publish to Waken-Wa in one click.

### ⚙️ Settings at a glance

<p align="center">
  <img src=".github/assets/preview/settings.png" alt="Settings" width="620">
</p>

One setting per row: connection, reported content, and performance mode all live on one page. Click the `?` next to an option to see what it does.

### 🧩 Optional extensions

<p align="center">
  <img src=".github/assets/preview/extensions.png" alt="Extensions" width="620">
</p>

Install WASM plugins to process samples, rewrite or take over actions, access declared files and hosts, connect to local IPC, and customize the client UI. Plugins run in a sandbox, list their permissions for you to confirm before install, and hot reload when changed. They can also use `force_rewrite` for native status rewriting and `site.card_css` for a default shared Waken-Wa card style, with device-specific overrides in the dashboard.

- **AI agent status**: reads local usage of Claude Code, Codex, and Whale, and reports it as your status while active
- **Discord status**: shows the app and window of each report as your Discord status

See [`docs/plugins.en.md`](./docs/plugins.en.md) for the complete capability list and development examples.

Plugins are off by default. Turn them on in the sidebar **Extensions** tab.

<p align="center">
  <img src="docs/assets/plugin-card-editor.png" alt="Plugin card editor" width="720">
</p>

### 🖥️ Stays in the background

On desktop, closing the window keeps the app in the tray, and it can launch at login. The sidebar collapses to an icon rail.

## Platform Support

| Platform | Status |
| --- | --- |
| Windows / macOS | All features |
| Linux | All features; Wayland supports GNOME / KDE, media capture needs `playerctl` |
| Android | Background sync, persistent notification, manual reports, inspirations, and plugins that declare Android, with phone and tablet layouts |
| iOS | Not fully supported yet |

> On Android, the client reports screen lock and interaction state (`metadata.screen_locked` / `metadata.screen_interactive`) and stops reporting stale apps and window titles while locked. Update the server to a version that accepts these fields before upgrading.

## Quick Start

1. Download the package for your platform from [Releases](https://github.com/Waken-Wa/waken-wa-reporter/releases)
2. Copy the device integration config from the Waken-Wa dashboard
3. Open the client and paste it during onboarding (Android can scan a QR code)
4. Click **Start sync** on **Overview**

> If macOS says the app cannot be opened, run `xattr -c <app path>`.

## Docs

- Configuration and usage: [`docs/configuration.en.md`](./docs/configuration.en.md)
- Development and builds: [`docs/development.en.md`](./docs/development.en.md)
- Linux Wayland foreground bridge: [`docs/linux-wayland-foreground-bridge.en.md`](./docs/linux-wayland-foreground-bridge.en.md)
- Backend error codes and frontend copy mapping: [`docs/backend-i18n.en.md`](./docs/backend-i18n.en.md)
- mint (a minimal reporter that runs without the client): [`mint/README_EN.md`](./mint/README_EN.md)
- Plugins: [`docs/plugins.en.md`](./docs/plugins.en.md); official plugin market: [Waken-Wa/plugin-market](https://github.com/Waken-Wa/plugin-market)

## Development

```bash
pnpm install
pnpm tauri dev
```

See [**docs/development.en.md**](./docs/development.en.md) for details.

## Star History

<a href="https://www.star-history.com/?repos=Waken-Wa%2Fwaken-wa-reporter&type=date&logscale=&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=Waken-Wa/waken-wa-reporter&type=date&theme=dark&logscale&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=Waken-Wa/waken-wa-reporter&type=date&logscale&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=Waken-Wa/waken-wa-reporter&type=date&logscale&legend=top-left" />
 </picture>
</a>

---

## License

Released under the [**MIT License**](LICENSE).
