<div align="right">
  <span>[<a href="./plugins.en.md">English</a>]</span>
  <span>[<a href="./plugins.md">简体中文</a>]</span>
</div>

# 插件

桌面端（Windows / macOS / Linux）和 Android 支持 WASM 插件，运行时基于 [Extism](https://extism.org)。插件在沙箱里运行，只能使用 `plugin.yaml` 中声明、并经过你确认的权限。插件目录里的文件有变化时会自动重新加载（热重载），不需要重启客户端。

## 能力清单

| 范围 | 当前能力 | 入口 |
| --- | --- | --- |
| 采样 | 提供状态、改写应用和窗口标题、跳过本次上报、附加 metadata | `provide`、`transform`、`metadata` |
| 强制改写 | 让原生状态改写独立于前台应用、窗口标题和插件总开关 | `force_rewrite: true` |
| 动作 | 改写、取消或接管自动上报、手动上报和发布灵感 | `before_action`、`action_middle`、`after_action` |
| 客户端界面 | CSS、界面脚本、概览扩展点和插件设置插槽 | `ui.style`、`ui.script`、`formatActivity` |
| 本机资源 | 指定网络、文件目录和本机 IPC 通道 | `allowed_hosts`、`allowed_paths`、`ipc` |
| 网站卡片 | 展示行、原生状态改写、插件包默认 CSS、共享样式和设备覆盖 | `metadata.plugins.<id>.display`、`site.card_css` |
| 通信 | 插件 WASM、界面脚本和本机程序之间交换 JSON 或 IPC 数据 | `on_message`、IPC Bridge |

网站样式的默认优先级是插件包的 `plugin-default` 共享样式，然后是后台保存的共享样式和设备专属样式。后台修改插件默认样式时会创建新的站点覆盖方案，插件包里的默认值继续保留。

插件可以：

- **处理采样**：提供状态、改写或过滤前台应用、往上报里附加字段
- **拦截行为**：在自动上报、手动上报、发布灵感前后介入，改写、取消或接管它们，也可以把结果转发出去（webhook）
- **定制界面**：用 CSS 覆盖样式，用脚本覆盖显示函数、往指定位置挂载自己的界面
- **通信**：通过 IPC Bridge 和自己的界面脚本、以及本机程序（例如 Discord）交换消息

官方插件维护在 [Waken-Wa/plugin-market](https://github.com/Waken-Wa/plugin-market)，也是最完整的示例：

| 插件 | 用到的能力 |
| --- | --- |
| [AI Agent 状态](https://github.com/Waken-Wa/plugin-market/tree/main/ai-agent-status) | `provide`、`metadata`、`on_message`、目录挂载、界面脚本、IPC Bridge 事件 |
| [Discord 状态](https://github.com/Waken-Wa/plugin-market/tree/main/discord-status) | `after_action`、本地 IPC、设置表单 |

---

## 使用插件

### 开启

在左侧「插件」标签页打开「插件」并保存。总开关关闭时，普通插件不会运行，界面定制也不会加载。声明 `force_rewrite: true` 且已启用的插件仍可运行 `provide` 和 `transform`。

### 安装

| 方式 | 做法 |
| --- | --- |
| 拖入安装 | 直接将一个或多个 `.zip` 插件包或 `.wasm` 拖进「扩展」页即可，支持批量逐一确认权限 |
| 本地文件 | 点安装行的文件按钮或拖放区，可一次选择一个或多个 `.zip` / `.wasm` |
| URL | 填写插件地址，点下载按钮 |
| 插件目录 | 点「打开插件目录」，把插件文件夹直接放进去 |

Android 上只有「本地文件」和「URL」两种方式。

前三种方式会先弹出权限确认框，确认后才安装并启用（多文件时按队列逐一审核，可跳过或取消全部）。直接放进目录的插件默认不运行，需要在列表里打开开关并确认权限。

插件更新后如果请求的权限变了（包括热重载），会自动停用并显示「权限有变化」，重新打开开关并确认后才会运行。

### 设置

插件在 `plugin.yaml` 里声明的设置项，会在插件下方的「插件设置」里生成表单：开关和选项改了立即保存，文本和数字在离开输入框时保存。保存后插件会重新加载，用新的值运行。

### 插件目录

| 平台 | 路径 |
| --- | --- |
| Windows | `%APPDATA%\com.waken-wa-reporter-rustc.app\plugins` |
| macOS | `~/Library/Application Support/com.waken-wa-reporter-rustc.app/plugins` |
| Linux | `~/.local/share/com.waken-wa-reporter-rustc.app/plugins` |

每个插件一个文件夹 `plugins/<id>/`，以 `.` 开头的文件夹会被忽略。文件夹里除了插件自己的文件，还有客户端写入的：

| 文件 | 内容 |
| --- | --- |
| `approval.json` | 你批准的权限；删除它等于停用插件 |
| `settings.json` | 设置表单里保存的值；插件更新时会保留 |

---

## 权限

权限由 `plugin.yaml` 推导，安装和启用前都会列出。标红的几项能让数据离开本机、访问文件或控制客户端。

| 权限 | 什么时候需要 | 能做什么 | 标红 |
| --- | --- | --- | --- |
| 访问网络 | 声明了 `allowed_hosts` | 通过 Extism 的 HTTP 接口请求这些主机 | 是 |
| 读写文件 | 声明了 `allowed_paths` | 读写映射进来的目录 | 是 |
| 连接本机程序 | 声明了 `ipc` | 通过 IPC Bridge 连接这些本地通道 | 是 |
| 接收应用广播 | 声明了 `broadcasts` | 接收这些 Android 应用广播，并在声明时向对应应用发送状态请求广播 | 是 |
| 运行界面脚本 | 声明了 `ui.script` | 在客户端界面里运行脚本，能读取和修改客户端的全部数据，包括 API Token | 是 |
| 读取上报内容 | 导出了 `after_action` | 每次动作完成后收到完整内容和结果 | 是 |
| 修改界面样式 | 声明了 `ui.style` | 改变客户端外观 | 否 |
| 改写上报 | 导出了 `provide`、`transform`、`metadata`、`before_action` 或 `action_middle` | 改写、拦截或接管要上报和发布的内容 | 否 |

---

## 开发插件

### 插件包

```text
my-plugin.zip
├── plugin.yaml
├── plugin.wasm
└── ui/              可选
    ├── style.css
    └── script.js
```

`plugin.yaml` 必须在压缩包根目录。直接安装单个 `.wasm` 时，客户端按导出的函数自动生成清单：`id` 和名称取文件名，版本 `0.0.0`，不能声明网络、文件、本地 IPC 和界面文件。

### plugin.yaml

```yaml
id: report-webhook
name:
  zh-CN: 上报 Webhook
  en-US: Report webhook
version: 1.0.0
platforms: [windows, macos, linux, android]
description:
  zh-CN: 把每次成功的上报转发到 Webhook。
  en-US: Forwards every accepted report to a webhook.
entry: plugin.wasm
hooks:
  - after_action
allowed_hosts:
  - hooks.example.com
settings:
  - key: webhook_url
    type: text
    label:
      zh-CN: Webhook 地址
      en-US: Webhook URL
    default: ""
```

| 字段 | 必填 | 说明 |
| --- | --- | --- |
| `id` | 是 | 插件标识，也是文件夹名；只能用字母、数字、`-`、`_` |
| `name` | 是 | 显示名称：字符串，或按语言写（`zh-CN`、`en-US`） |
| `version` | 是 | 版本号 |
| `platforms` | 支持 Android 时必填 | 插件支持的平台：`windows`、`macos`、`linux`、`android`。见下方「平台声明」 |
| `force_rewrite` | 否 | 写 `true` 后，已启用插件的 `provide` 和 `transform` 仍会运行，即使插件总开关、前台应用上报或窗口标题上报开关关闭。它只强制原生状态改写，不强制 `metadata`、动作 hook 或插件界面。 |
| `site` | 否 | 网站卡片默认样式。`site.card_css` 会在站点声明 `pluginDisplay.css` 时随插件卡片上报，云端首次发现后保存为共享样式。 |
| `description` | 否 | 说明，显示在插件名旁的 `?` 里；可按语言写 |
| `entry` | 是 | `.wasm` 文件，相对插件文件夹 |
| `hooks` | 是 | 插件实现的 hook，见下文 |
| `interval_ms` | 否 | `provide` 的调用间隔，默认 10000 |
| `allowed_hosts` | 否 | 允许访问的主机，支持 `*.example.com` |
| `allowed_paths` | 否 | 目录映射：`本机目录: 插件内路径`，本机目录支持占位符 |
| `ipc` | 否 | 允许连接的本地通道，`discord-ipc-*` 匹配前缀 |
| `broadcasts` | 否 | 允许监听的 Android 应用广播，挂载到 `/broadcasts/<action>`，见下方「Android 广播」 |
| `settings` | 否 | 设置表单 |
| `ui` | 否 | 界面文件：`style`（CSS）、`script`（ES 模块） |
| `config` | 否 | 固定的字符串键值，插件用 Extism 的 config 接口读取 |

出现未知字段时插件加载失败，错误显示在插件列表里。

#### 平台声明

客户端在安装、加载和启用插件时检查 `platforms`。当前平台不在列表里时，插件不会安装或运行，并显示错误。

- 不写 `platforms` 等于 `[windows, macos, linux]`，已有的桌面插件不用改。
- 要在 Android 上运行，必须写明 `android`。单个 `.wasm` 没有清单，不能声明平台，所以只能在桌面端安装。
- v1.0.2 及更早的客户端不认识这个字段，会拒绝加载写了 `platforms` 的插件。

#### Android 上的差异

- `process_name` 是包名，例如 `com.tencent.mm`；`process_title` 是窗口标题，读不到时是应用名。
- 插件会在两个进程里各加载一份：后台进程运行采样 hook 和 `report_activity`；界面进程运行 `submit_activity`、`publish_inspiration` 和 `on_message`。两份的全局变量互不相通。
- 在后台进程里调用 `waken_emit` 会返回 `error`，因为那里没有界面。
- 没有用户主目录，`~` 开头的 `allowed_paths` 不会挂载；也没有 Discord 这类桌面程序的本机 IPC 通道。

#### Android 广播（`broadcasts`）

Android 插件可以在 `plugin.yaml` 里声明要监听的外部应用广播，由后台上报进程代为注册接收器并落盘到插件隔离目录 `/broadcasts/<action>`，收到广播后会自动清除对应插件的 `provide` 缓存并触发一次采样：

```yaml
broadcasts:
  - action: com.bandport.health.ACTION_STATE_EVENT
    request_action: com.bandport.health.ACTION_REQUEST_STATE
    request_package: com.bandport.health
    key_extra: event_type
```

| 字段 | 必填 | 说明 |
| --- | --- | --- |
| `action` | 是 | 要监听的 Android 广播 Action（含 `.` 的合法标识符） |
| `request_action` | 否 | 监听启动时主动发送的一次性状态请求广播（必须与 `request_package` 成对出现） |
| `request_package` | `request_action` 存在时必填 | 接收请求广播的目标应用包名（使用显式定向广播发送，兼容 Android 8+） |
| `key_extra` | 否 | 按字符串 extra 值分文件保存最新载荷的字段名，默认 `event_type` |

插件内通过标准文件接口读取 `/broadcasts/<action>/latest.json` 或 `/broadcasts/<action>/by_type/<value>.json`，文件内容为统一 JSON 包装：

```json
{
  "action": "com.bandport.health.ACTION_STATE_EVENT",
  "received_at": 1766550000123,
  "extras": {
    "event_type": "device_status",
    "payload_json": "{...}"
  }
}
```

#### settings

| 字段 | 必填 | 说明 |
| --- | --- | --- |
| `key` | 是 | 配置键，插件用 `config::get(key)` 读取 |
| `type` | 是 | `text`、`number`、`toggle`、`select` |
| `label` | 是 | 名称，按语言写 |
| `help` | 否 | 说明，显示在 `?` 里，按语言写 |
| `default` | 是 | 默认值，类型要和 `type` 对应 |
| `options` | `select` 必填 | `- { value: …, label: { zh-CN: …, en-US: … } }` |

插件读到的都是字符串：开关是 `"true"` / `"false"`，数字是它的十进制写法。**空字符串会被 Extism 当作「没有这个值」**，所以文本设置要按「没有值即空」处理，例如 Rust 里 `config::get(key)?.unwrap_or_default()`。

#### allowed_paths 占位符

| 写法 | 含义 |
| --- | --- |
| `~/.codex` | 用户主目录下的路径 |
| `${CODEX_HOME:-~/.codex}` | 环境变量 `CODEX_HOME`，没有设置时用后面的默认值 |
| `{setting:whale_data_dir}` | 插件自己某个设置项的值；改设置后重新挂载，不需要重新批准 |

本机上不存在的目录、没有设置的变量（且没有默认值）、空的设置项，都**不会挂载**，插件读这个路径时什么也找不到。确认框会显示每一项展开后的实际路径。

#### 客户端附加的配置

| 键 | 值 |
| --- | --- |
| `waken.locale` | 客户端语言，`zh-CN` 或 `en-US`，用来本地化插件输出的文字 |
| `waken.utc_offset_minutes` | 本地时区相对 UTC 的分钟数（WASI 没有时区数据，按本地日期统计时要用） |
| `waken.pid` | 客户端的进程 ID（有的本地 RPC 协议需要，例如 Discord） |

设置项和 `config` 同名时，设置项的值优先。

### 运行规则

- 每个 hook 是插件导出的函数，输入输出都是 JSON 字符串。没有在 `hooks` 里声明的函数不会被调用；输出 `null` 表示不做处理。
- 多个插件按 `id` 字母顺序依次执行。
- 每次调用最长 **2 秒**，内存上限 **16 MiB**。读大文件要分批：把进度存在插件内存里，下次调用接着读（参考 AI Agent 状态插件）。
- 插件实例在加载期间一直存在，全局变量在多次调用之间保留；重新加载（热重载、改设置、重新启用）后从头开始。
- 前台应用或窗口标题的上报开关关闭时，只有声明 `force_rewrite: true` 的插件能看到真实值，其他插件看到空字符串。插件没有改写的字段不会上报。
- `force_rewrite: true` 只让 `provide` 和 `transform` 独立于上报开关运行。它不会打开插件的其他 hook，也不会让未启用或未批准的插件运行。
- 调用失败（超时、崩溃、输出不是 JSON）时，错误显示在插件列表里，并停止这一次处理：
  - 采样 hook 失败：本次采样不上报
  - `before_action` / `action_middle` 失败：动作失败。自动上报记一条失败日志，手动上报和发布灵感会提示错误
  - `after_action` 失败：只记录错误，动作结果不变

### Hook 一览

| Hook | 类型 | 时机 |
| --- | --- | --- |
| `provide` | 采样 | 每次采样，按 `interval_ms` 节流 |
| `transform` | 采样 | 每次采样 |
| `metadata` | 采样 | 每次采样 |
| `before_action` | 动作（beforeAction） | 动作执行前 |
| `action_middle` | 动作（ActionHandlerMiddle） | 内置处理之前，可以接管 |
| `after_action` | 动作（afterAction） | 动作完成后 |
| `on_message` | IPC Bridge | 插件的界面脚本发来请求时 |

```text
采集前台应用
  → provide → transform → metadata                              采样 hook，每次采样
  → 去重：内容没变且未到心跳时间则不上报
  → before_action → action_middle → 发送请求 → after_action        动作 hook
```

手动上报和发布灵感没有采样阶段，只经过动作 hook。

### 采样 hook

只在后台同步时运行，作用于采集到的前台状态。三个 hook 的输入相同：

```json
{
  "process_name": "WeChat.exe",
  "process_title": "张三",
  "screen_locked": false,
  "screen_interactive": true,
  "do_not_disturb": false,
  "server": { "pluginNamespace": "plugins", "pluginDisplay": { "maxRows": 3, "…": "…" } }
}
```

`server` 是站点在 `/api/activity/verify` 里声明的能力，后台同步开始时读取一次；没读到时（没网、设备待审核）为 `null`，下一次上报成功后再读。旧版站点不声明，始终为 `null`。插件可以据此决定发哪些字段，见下方「在网站上显示」。

| Hook | 输出 |
| --- | --- |
| `provide` | `null`，或 `{"process_name": "…", "process_title": "…"}`（字段可省略），覆盖当前状态。每隔 `interval_ms` 调用一次，期间复用上次结果 |
| `transform` | `null`；`{"skip": true}` 本次不上报；或 `{"process_name": "…", "process_title": "…"}` 改写。后一个插件拿到前一个改写后的结果。配合 `force_rewrite: true` 时，这个原生改写不受前台应用和窗口标题上报开关控制 |
| `metadata` | 对象，合并进上报的 `metadata`；同名字段后者覆盖前者。附加的字段参与去重，内容变化时立即上报 |

### 动作 hook

| `action` | 触发时机 | `payload` |
| --- | --- | --- |
| `report_activity` | 后台同步发送一次上报（含心跳） | 上报请求体（`POST /api/activity` 的 JSON） |
| `submit_activity` | 在「手动上报」页提交 | 同上 |
| `publish_inspiration` | 发布灵感 | 灵感请求体 |

执行顺序：所有插件的 `before_action` 依次执行 → 第一个在 `action_middle` 返回 `result` 的插件接管 → 没有被接管时发送请求 → 所有插件的 `after_action` 收到结果。

`report_activity` 的 payload 示例：

```json
{
  "generatedHashKey": "9c1f4e7a2b6d8035e1a4c7f2b9d6e3a0",
  "process_name": "Code.exe",
  "process_title": "plugins.md - waken-wa-reporter",
  "device": "DESKTOP-WORK",
  "battery_level": 82,
  "is_charging": true,
  "device_type": "desktop",
  "push_mode": "realtime",
  "metadata": { "media": { "title": "夜に駆ける", "singer": "YOASOBI" } }
}
```

`publish_inspiration` 的 payload 字段：`title`、`content`、`contentLexical`、`imageDataUrl`、`generatedHashKey`、`attachCurrentStatus`、`preComputedStatusSnapshot`、`attachStatusDeviceHash`、`attachStatusActivityKey`、`attachStatusIncludeDeviceInfo`。

#### before_action

输入 `{"action": "report_activity", "payload": { … }}`。

| 输出 | 效果 |
| --- | --- |
| `null` | 不处理 |
| `{"payload": { … }}` | 替换 payload；必须完整合法，否则动作失败 |
| `{"cancel": true, "reason": "…"}` | 取消。自动上报跳过这一次；手动上报和发布灵感提示 `<插件 id>: <reason>` |

#### action_middle

在所有 `before_action` 之后、内置处理之前调用，输入同上（最终的 payload）。

| 输出 | 效果 |
| --- | --- |
| `null` | 交给内置处理 |
| `{"result": <任意 JSON>}` | 插件自己处理了，不发送内置请求。自动上报视为成功，`result` 记为服务器响应；手动上报和发布灵感把 `result` 返回给界面 |

#### after_action

输出被忽略。

```json
{
  "action": "report_activity",
  "payload": { … },
  "ok": true,
  "result": { "success": true },
  "error": null
}
```

`result` 是服务器返回的 JSON（不是 JSON 时为原始文本，失败时为 `null`）。设备待审核（HTTP 202）时 `ok` 为 `false`，`error` 为提示文字。被 `before_action` 取消的动作不会触发 `after_action`。

---

### 在网站上显示

插件自己的数据写在 `metadata.plugins.<插件 id>` 下，不要直接写在 `metadata` 顶层。其中 `display` 是给访客看的展示行：

```json
{
  "plugins": {
    "demo-weather": {
      "display": {
        "card": "weather",
        "rows": [{ "icon": "sun", "text": "上海 晴 23°C", "detail": "湿度 41%", "url": "https://…" }]
      },
      "temperature": 23
    }
  }
}
```

- 最多 3 行。`text` 必填，`detail` 和 `url` 可选；长度上限、可用的 Lucide 图标名都在 `server.pluginDisplay` 里，`url` 只能是 https。全部按纯文本显示。
- `card` 是卡片名，可选，站长写 CSS 时可以按它区分。
- 站长在 Waken-Wa 后台「插件卡片」里注册这个插件之前，访客看不到 `plugins` 里的任何内容。注册后，展示行会显示在首页状态和 SVG 状态卡上，其他字段可以逐个设为公开，站长还能给这张卡片单独写 CSS。
- 只在 `server.pluginDisplay` 存在时才发 `display`，旧站点不认识它。AI Agent 状态插件就是这样做的：旧站点只收到 `aiAgent`，新站点同时收到卡片。
- 原生写法和卡片写法可以同时使用。`transform` 改写设备的原生状态，`metadata.plugins.<插件 id>.display` 提供卡片内容。卡片 CSS 还支持顶层 `:host { ... }`，用于重排整个首页设备卡。普通 `.plugin-card-*` 选择器只作用于插件卡片本身。
- 插件包可以在 `plugin.yaml` 的 `site.card_css` 提供默认共享样式。站点首次收到它时会自动创建不可直接覆盖的 `plugin-default` 共享方案。后台编辑并保存时会创建新的站点覆盖方案，设备专属方案优先，原始插件默认样式保留。
- 站点后台可以为每个插件卡设置展示优先级。数值越小越靠前，同优先级按插件 id 稳定排序，旧注册默认使用 `100`。

后台插件卡编辑器示例：

![插件卡片编辑器](assets/plugin-card-editor.png)

卡片预览支持卡片写法和原生行写法：

![插件卡片预览](assets/plugin-card-preview.png)

![原生状态行预览](assets/plugin-card-native-row.png)

## 界面定制

界面文件只在插件启用、且已保存的总开关为开时加载，插件目录有变化时自动重新加载。

### 样式（CSS 覆盖）

`ui.style` **必须是相对插件目录的 CSS 文件路径**（如 `ui/style.css`，不能把整段 CSS 内联写进 `plugin.yaml`）。样式表加在客户端自己的样式之后，建议优先覆写固定变量（完整变量表与版本锁定规范见 [`plugin-market/GUIDE.md`](https://github.com/Waken-Wa/plugin-market/blob/main/GUIDE.md)）：

```css
:root {
  --accent: #7c3aed;        /* 主强调色 */
  --accent-faint: #ede9fe;  /* 主色浅底容器 */
  --body: #fffdf8;          /* 主面板与抬升控件底色 */
  --surface-group: #f7f4ec; /* 分组卡片底色 */
  --well: #f4f1ea;          /* 窗口外框与侧栏底色 */
  --radius-panel: 20px;     /* 主面板圆角 */
  --radius-group: 14px;     /* 分组卡片圆角 */
  --radius-field: 10px;     /* 输入框圆角 */
}
```

不要在客户端主题里混用网站端变量（`--foreground` / `--background`）。类名可能随客户端版本调整，覆盖具体元素时请固定目标客户端版本测试。

### 界面脚本

`ui.script` 是一个 ES 模块，在客户端界面里运行。默认导出的函数会收到插件 API，返回的函数在重新加载时被调用，用来清理：

```js
export default function setup(waken) {
  const stop = waken.bridge.on("preview", (params) => console.log(params));
  return () => stop();
}
```

| API | 说明 |
| --- | --- |
| `waken.id` | 插件 id |
| `waken.locale` | 当前语言，`zh-CN` 或 `en-US` |
| `waken.settings` | 设置表单的当前值 |
| `waken.t(text)` | 从 `{ "zh-CN": …, "en-US": … }` 里取当前语言 |
| `waken.override(name, fn)` | 覆盖扩展点函数 |
| `waken.mount(slot, render)` | 往插槽里挂载界面；`render(element)` 可以返回清理函数 |
| `waken.bridge.call(method, params)` | 调用插件的 `on_message`，返回 `result`，失败时抛出错误 |
| `waken.bridge.on(method, handler)` | 接收插件用 `waken_emit` 发来的事件，返回取消订阅函数 |

#### 扩展点

| 名称 | 签名 | 作用 |
| --- | --- | --- |
| `formatActivity` | `(activity, view) => view` | 概览里当前活动的显示。`activity` 是 `{ processName, processTitle, media, metadata }`，`view` 是 `{ title, subtitle }`（前一个插件处理后的结果） |

```js
export default function setup(waken) {
  waken.override("formatActivity", (activity, view) =>
    activity.processName === "Code.exe" ? { ...view, title: "写代码中" } : view,
  );
}
```

#### 插槽

| 名称 | 位置 |
| --- | --- |
| `overview` | 概览页当前活动下方 |
| `plugin-settings` | 这个插件的「插件设置」末尾 |

插槽里可以直接使用客户端的类名（如 `setting-row`、`setting-copy`），和原生设置行保持一致。

---

## IPC Bridge

插件、界面脚本和本机程序之间统一用 JSON 消息通信，沿用常见的请求 / 响应格式：

| 消息 | 格式 |
| --- | --- |
| 请求 | `{"id": 1, "method": "preview", "params": …}` |
| 成功响应 | `{"result": …}` |
| 失败响应 | `{"error": {"message": "…"}}` |
| 事件 | `{"method": "preview", "params": …}` |

### 界面脚本 ↔ 插件

- **界面 → 插件**：`waken.bridge.call(method, params)` 把请求交给插件导出的 `on_message`（需要在 `hooks` 里声明），插件返回响应。
- **插件 → 界面**：插件调用宿主函数 `waken_emit({"method", "params"})`，界面用 `waken.bridge.on(method)` 接收。

```rust
#[plugin_fn]
pub fn on_message(Json(message): Json<Value>) -> FnResult<Json<Value>> {
    Ok(Json(match message["method"].as_str() {
        Some("ping") => json!({ "result": "pong" }),
        _ => json!({ "error": { "message": "unknown method" } }),
    }))
}
```

### 插件 ↔ 本机程序

插件可以连接 `ipc` 里声明的本地通道（Windows 命名管道 `\\.\pipe\<名称>`；macOS / Linux 在 `XDG_RUNTIME_DIR`、`TMPDIR`、`TMP`、`TEMP`、`/tmp` 中查找同名 socket）。数据是原始字节，用 base64 传递，协议由插件自己实现。

### 宿主函数

所有宿主函数都在 Extism 的 `extism:host/user` 命名空间，接收一个 JSON 字符串，返回 `{"result": …}` 或 `{"error": {"message": …}}`：

| 函数 | 输入 | 结果 |
| --- | --- | --- |
| `waken_emit` | `{"method", "params"}` | `null`；事件发给这个插件的界面脚本 |
| `waken_ipc_open` | `{"endpoint": "discord-ipc-0"}` | 连接句柄（数字）；端点必须在 `ipc` 中声明 |
| `waken_ipc_write` | `{"handle", "data": "<base64>"}` | `null` |
| `waken_ipc_read` | `{"handle", "timeout_ms": 500}` | 读到的数据（base64），超时为 `null`；`timeout_ms` 最大 1000 |
| `waken_ipc_close` | `{"handle"}` | `null` |

插件停用、卸载或重新加载时，它打开的连接会自动关闭。

```rust
#[host_fn]
extern "ExtismHost" {
    fn waken_emit(input: String) -> String;
    fn waken_ipc_open(input: String) -> String;
    fn waken_ipc_write(input: String) -> String;
    fn waken_ipc_read(input: String) -> String;
    fn waken_ipc_close(input: String) -> String;
}
```

---

## 构建

用 Rust 时，依赖 [extism-pdk](https://crates.io/crates/extism-pdk)，**建议精确锁定依赖版本**（与官方 [`plugin-market`](https://github.com/Waken-Wa/plugin-market/blob/main/GUIDE.md) 保持一致）：

```toml
[lib]
crate-type = ["cdylib"]

[dependencies]
extism-pdk = "=1.4.1"
serde = { version = "=1.0.230", features = ["derive"] }
serde_json = "=1.0.157"
```

```bash
rustup target add wasm32-wasip1
cargo build --release --locked --target wasm32-wasip1
```

需要读文件（`allowed_paths`）时必须编译为 `wasm32-wasip1`；不读文件的插件也可以用 `wasm32-unknown-unknown`。把产物改名为 `plugin.wasm`，和 `plugin.yaml`、`ui/` 一起打成 zip。官方插件的打包脚本见 [`plugin-market/package.sh`](https://github.com/Waken-Wa/plugin-market/blob/main/package.sh)。

Extism 也提供 Zig、Go、JavaScript、AssemblyScript 等语言的 PDK，导出同名函数即可。

## 示例

### 转发上报到 Webhook

`plugin.yaml` 见上文。

```rust
use extism_pdk::*;
use serde_json::Value;

#[plugin_fn]
pub fn after_action(Json(event): Json<Value>) -> FnResult<Json<Value>> {
    let url = config::get("webhook_url")?.unwrap_or_default();
    if event["ok"] == true && !url.is_empty() {
        let request = HttpRequest::new(&url)
            .with_method("POST")
            .with_header("Content-Type", "application/json");
        http::request::<String>(&request, Some(event.to_string()))?;
    }
    Ok(Json(Value::Null))
}
```

### 隐藏聊天对象，打开密码管理器时停止上报

`hooks` 写 `transform` 和 `before_action`。

```rust
use extism_pdk::*;
use serde_json::{json, Value};

#[plugin_fn]
pub fn transform(Json(sample): Json<Value>) -> FnResult<Json<Value>> {
    if sample["process_name"] == "WeChat.exe" {
        return Ok(Json(json!({ "process_title": "聊天中" })));
    }
    Ok(Json(Value::Null))
}

#[plugin_fn]
pub fn before_action(Json(event): Json<Value>) -> FnResult<Json<Value>> {
    if event["action"] == "report_activity" && event["payload"]["process_name"] == "KeePassXC.exe" {
        return Ok(Json(json!({ "cancel": true, "reason": "password manager" })));
    }
    Ok(Json(Value::Null))
}
```

### 只换主题色

不需要 hook 时，`hooks` 写空列表 `[]`，`entry` 指向一个只导出空函数的 `.wasm`，`ui.style` 指向样式表：

```css
:root {
  --accent: #db2777;
}
```
