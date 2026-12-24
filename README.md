<div align="right">
  <span>[<a href="./README_EN.md">English</a>]</span>
  <span>[<a href="./README.md">简体中文</a>]</span>
</div>

> 🌙 把今天做过的事，安静地同步给自己。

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

✨ [Waken-Wa](https://github.com/MoYoez/waken-wa) 的跨端客户端

🎗️ 把正在用的应用、正在听的歌和随手写下的想法，同步到你的 Waken-Wa 主页

> 基于 `Tauri 2 + Vue 3 + Rust`，支持 Windows、macOS、Linux 和 Android

## 可以用来做什么？

### 📡 后台自动同步

<p align="center">
  <img src=".github/assets/preview/logs.png" alt="Sync logs" width="620">
</p>

自动采集前台应用、窗口标题和正在播放的媒体，按性能模式定时上报。每条上报都能在「同步日志」里看到原始内容，出了问题一眼就能定位。

### ✍️ 灵感随手发

<p align="center">
  <img src=".github/assets/preview/inspiration.png" alt="Inspiration" width="620">
</p>

富文本编辑器写下想法，可附带头图和当前状态快照，一键发布到 Waken-Wa。

### ⚙️ 设置一目了然

<p align="center">
  <img src=".github/assets/preview/settings.png" alt="Settings" width="620">
</p>

一行一个配置项：连接、上报内容、性能模式都在一页。看不懂的选项点旁边的 `?` 查看说明。

### 🧩 可选扩展

<p align="center">
  <img src=".github/assets/preview/extensions.png" alt="Extensions" width="620">
</p>

安装 WASM 插件来处理采样、改写或接管动作、访问声明的文件和网络、连接本机 IPC，并定制客户端界面。插件在沙箱里运行，安装前会列出权限请你确认，修改后自动热重载。插件还可以用 `force_rewrite` 独立改写原生状态，用 `site.card_css` 给 Waken-Wa 卡片提供默认共享样式，后台可继续按设备覆盖。

- **AI Agent 状态**：只读统计本机 Claude Code、Codex、Whale 的用量，活跃时作为状态上报
- **Discord 状态**：把每次上报的应用和窗口同步到 Discord 个人状态

完整能力和开发示例见 [`docs/plugins.md`](./docs/plugins.md)。

插件默认关闭，在左侧栏「扩展」中按需开启。

<p align="center">
  <img src="docs/assets/plugin-card-editor.png" alt="Plugin card editor" width="720">
</p>

### 🖥️ 常驻后台

桌面端关闭窗口后驻留托盘，支持开机自启动；侧栏可收起成图标栏，不占地方。

## 平台支持

| 平台 | 状态 |
| --- | --- |
| Windows / macOS | 支持全部功能 |
| Linux | 支持全部功能；Wayland 已适配 GNOME / KDE，媒体采集依赖 `playerctl` |
| Android | 支持后台同步、常驻通知、手动上报、灵感发布和声明了 Android 的插件，手机与平板自适应 |
| iOS | 暂未完整适配 |

> Android 端会上报锁屏与交互状态（`metadata.screen_locked` / `metadata.screen_interactive`），锁屏时不再上报旧的应用和窗口标题。升级前请先更新到支持这两个字段的服务端。

## 快速开始

1. 前往 [Releases](https://github.com/Waken-Wa/waken-wa-reporter/releases) 下载对应平台的安装包
2. 在 Waken-Wa 后台复制设备的接入配置
3. 打开客户端，在引导中粘贴导入（Android 可扫码）
4. 在「概览」点击「开始同步」

> macOS 若提示「应用无法打开」，可执行 `xattr -c <应用路径>`

## 文档

- 配置与使用：[`docs/configuration.md`](./docs/configuration.md)
- 开发与构建：[`docs/development.md`](./docs/development.md)
- Linux Wayland 前台窗口桥接：[`docs/linux-wayland-foreground-bridge.md`](./docs/linux-wayland-foreground-bridge.md)
- 后端错误码与前端文案映射：[`docs/backend-i18n.md`](./docs/backend-i18n.md)
- mint（不需要客户端的最小化上报程序）：[`mint/README.md`](./mint/README.md)
- 插件：[`docs/plugins.md`](./docs/plugins.md)，官方插件市场：[Waken-Wa/plugin-market](https://github.com/Waken-Wa/plugin-market)

## 开发

```bash
pnpm install
pnpm tauri dev
```

更多说明见 [**docs/development.md**](./docs/development.md)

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

本项目以 [**MIT License**](LICENSE) 授权发布。
