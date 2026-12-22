<div align="right">
  <span>[<a href="./README_EN.md">English</a>]</span>
  <span>[<a href="./README.md">简体中文</a>]</span>
</div>

# 官方插件

Waken-Wa Reporter 的官方 WASM 插件，单独发布在 [Releases](https://github.com/Waken-Wa/waken-wa-reporter/releases)，在「设置 → 扩展 → 插件」安装。插件机制、权限和开发方式见 [`docs/plugins.md`](../docs/plugins.md)。

| 插件 | 文件 | 作用 |
| --- | --- | --- |
| AI Agent 状态 | `ai-agent-status-<版本>.zip` | 统计本机 Claude Code、Codex 和 Whale 的用量，AI 工具活跃时作为状态上报 |
| Discord 状态 | `discord-status-<版本>.zip` | 每次上报成功后，把当前应用和窗口标题同步到 Discord 个人状态 |

## AI Agent 状态

只读本机日志统计用量，不读取对话内容和密钥。

- 每 10 秒统计一次今天的用量；有 AI 工具在「活跃窗口」内使用过时，用 AI 状态替换前台状态（可关闭）
- 上报里附加 `metadata.aiAgent`：角色、心情、活跃来源、今日用量（按「用量精度」处理）、轮数
- 日志很大时分批读取，每次最多读约 1.2 秒。刚启用时用量会在一分钟左右逐步补齐，之后每次只读新增内容
- 插件设置里有「状态预览」，通过 IPC Bridge 实时显示插件算出的状态

**权限**

| 权限 | 用途 |
| --- | --- |
| 访问网络：`127.0.0.1` | 读取本机 Magpie 服务的剩余配额 |
| 读写文件 | 读取 `${CODEX_HOME:-~/.codex}`、`${CLAUDE_CONFIG_DIR:-~/.claude}` 和设置里的 Whale 数据目录（只读使用） |
| 运行界面脚本 | 设置里的状态预览 |
| 改写上报 | 活跃时替换前台状态、附加 `aiAgent` |

**设置**：活跃时替换前台状态、称呼、角色、用量精度、活跃窗口、「狂炫」阈值、Magpie 配额探测与端口、Whale 数据目录。

## Discord 状态

需要 Discord 桌面版正在运行，并在 [Discord 开发者后台](https://discord.com/developers/applications) 创建一个应用。

- 每次上报成功后更新状态：第一行是应用名，第二行是窗口标题；关闭「显示窗口标题」时显示正在播放的歌曲
- 显示内容变化时重新计时
- 通过 IPC Bridge 连接 Discord 的本地管道（`discord-ipc-0` … `discord-ipc-9`），Discord 重启后下一次上报会自动重连
- 客户端退出或停用插件时连接关闭，Discord 会清除状态

**权限**

| 权限 | 用途 |
| --- | --- |
| 连接本机程序：`discord-ipc-*` | 和 Discord 桌面版通信 |
| 读取上报内容 | 拿到每次上报的应用、标题和播放内容 |

**设置**：Application ID、显示窗口标题。

## 示例插件：网站卡片

[`examples/`](examples/) 里的三个插件演示怎样在 Waken-Wa 网站上显示自己的卡片（`metadata.plugins.<插件 id>.display`，见 [`docs/plugins.md`](../docs/plugins.md#在网站上显示)）。它们不随 Release 发布，需要时自己构建。站点要支持插件卡片，并在后台「插件卡片」里注册对应插件后才会显示；卡片样式可以在那里单独写 CSS。

| 插件 | 用到的能力 | 卡片 |
| --- | --- | --- |
| [代码卡](examples/coding-card) `coding-card` | `transform` 改写窗口标题，`metadata` 附加卡片，插件内存记录今日时长 | 正在写的语言、项目和今日时长；默认把上报的标题改成「项目 - 编辑器」，文件名留在本机 |
| [会议卡](examples/meeting-card) `meeting-card` | `force_rewrite` + `transform` 改写状态，`metadata` 附加卡片 | Zoom、Teams、腾讯会议等在前台时，状态改为「会议中」，不上报会议标题，卡片显示已开多久。状态改写不受 reporter 的普通上报开关控制 |
| [天气卡](examples/weather-card) `weather-card` | `allowed_hosts` 联网，结果缓存 | 设置地点的当前天气（Open-Meteo）；获取失败时保留上一次的卡片，不影响上报 |

三个插件都只在 `server.pluginDisplay` 存在时才发卡片，旧版站点不受影响。构建后把 `plugin.yaml` 和 `target/wasm32-wasip1/release/<名称>.wasm`（改名为 `plugin.wasm`）放进同一个文件夹，在「设置 → 扩展 → 插件」里点「打开插件目录」把文件夹放进去，再在列表里打开开关并确认权限；也可以把文件夹里的内容打成 zip，用文件按钮安装。

## 构建

需要 Rust 和 `wasm32-wasip1` 目标：

```bash
rustup target add wasm32-wasip1
bash package.sh
```

产物在 `dist/`：每个插件一个文件夹（可以直接放进插件目录）和一个 zip（用于安装和发布）。
