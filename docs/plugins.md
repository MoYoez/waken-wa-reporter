<div align="right">
  <span>[<a href="./plugins.en.md">English</a>]</span>
  <span>[<a href="./plugins.md">简体中文</a>]</span>
</div>

# 插件

桌面端（Windows / macOS / Linux）支持 WASM 插件，运行时基于 [Extism](https://extism.org)。插件在沙箱里运行，只能使用 `plugin.yaml` 中声明、并经过你确认的权限。

插件目录里的文件有变化时会自动重新加载（热重载），不需要重启客户端。

## 开启与安装

1. 在「设置 → 扩展」打开「插件」并保存。总开关关闭时，已安装的插件也不会运行。
2. 选择一种安装方式：
   - **本地文件**：选择 `.zip` 插件包或单个 `.wasm` 文件
   - **URL**：填写插件地址，客户端下载后先展示权限
   - **插件目录**：点「打开插件目录」，把插件文件夹直接放进去
3. 前两种方式会先弹出权限确认框，确认后才安装并启用。直接放进目录的插件默认不运行，需要在列表里打开开关并确认权限。
4. 插件更新后如果请求的权限变了，会自动停用，列表里显示「权限有变化」。重新打开开关并确认后才会运行。

插件目录位置：

| 平台 | 路径 |
| --- | --- |
| Windows | `%APPDATA%\com.waken-wa-reporter-rustc.app\plugins` |
| macOS | `~/Library/Application Support/com.waken-wa-reporter-rustc.app/plugins` |
| Linux | `~/.local/share/com.waken-wa-reporter-rustc.app/plugins` |

每个插件一个文件夹：`plugins/<id>/`。以 `.` 开头的文件夹会被忽略。

## 权限

权限由 `plugin.yaml` 推导，安装和启用前都会列出来。前三项在确认框里标红，因为它们能让数据离开本机或访问文件。

| 权限 | 什么时候需要 | 能做什么 |
| --- | --- | --- |
| 访问网络 | 声明了 `allowed_hosts` | 通过 Extism 的 HTTP 接口请求这些主机 |
| 读写文件 | 声明了 `allowed_paths` | 读写映射进来的目录 |
| 读取上报内容 | 导出了 `after_action` | 每次动作完成后收到完整内容和结果，可以做 webhook |
| 改写上报 | 导出了其他任意 hook | 改写、拦截或接管要上报和发布的内容 |

确认后，客户端在插件文件夹里写入 `approval.json` 记录批准的权限。删除这个文件等于停用插件。

## 插件包

```text
report-webhook.zip
├── plugin.yaml
└── plugin.wasm
```

### plugin.yaml

```yaml
id: report-webhook
name: 上报 Webhook
version: 1.0.0
description: 把每次成功的上报转发到 Webhook。
entry: plugin.wasm
hooks:
  - after_action
allowed_hosts:
  - hooks.example.com
config:
  webhook_url: https://hooks.example.com/waken
```

| 字段 | 必填 | 说明 |
| --- | --- | --- |
| `id` | 是 | 插件标识，也是文件夹名；只能用字母、数字、`-`、`_` |
| `name` | 是 | 显示名称 |
| `version` | 是 | 版本号 |
| `description` | 否 | 说明，显示在插件名旁边的 `?` 里 |
| `entry` | 是 | `.wasm` 文件，相对插件文件夹 |
| `hooks` | 是 | 插件实现的 hook，见下文 |
| `interval_ms` | 否 | `provide` 的调用间隔，默认 10000 |
| `allowed_hosts` | 否 | 允许访问的主机，支持 `*.example.com` |
| `allowed_paths` | 否 | 目录映射：`本机目录: 插件内路径` |
| `config` | 否 | 字符串键值，插件用 Extism 的 config 接口读取 |

出现未知字段时，插件加载失败，错误显示在插件列表里。

### 单个 .wasm

直接安装 `.wasm` 时，客户端会自动生成清单：`id` 和 `name` 取文件名（不含扩展名），`version` 为 `0.0.0`，`hooks` 按导出的函数识别。这种方式无法声明网络和文件权限。

## 运行规则

- 每个 hook 是插件导出的一个函数，输入和输出都是 JSON 字符串。
- 没有在 `hooks` 里声明的函数不会被调用。输出 `null` 表示不做处理。
- 多个插件按 `id` 字母顺序依次执行。
- 每次调用最长 2 秒，内存上限 16 MiB。
- 调用失败（超时、崩溃、输出不是 JSON）时，错误显示在插件列表里，并停止这一次处理：
  - 采样 hook 失败：本次采样不上报
  - `before_action` / `action_middle` 失败：动作失败。自动上报记一条失败日志，手动上报和发布灵感会提示错误
  - `after_action` 失败：只记录错误，动作结果不变

## Hook 一览

| Hook | 类型 | 时机 |
| --- | --- | --- |
| `provide` | 采样 | 每次采样，按 `interval_ms` 节流 |
| `transform` | 采样 | 每次采样 |
| `metadata` | 采样 | 每次采样 |
| `before_action` | 动作（beforeAction） | 动作执行前 |
| `action_middle` | 动作（ActionHandlerMiddle） | 内置处理之前，可以接管 |
| `after_action` | 动作（afterAction） | 动作完成后 |

完整流程：

```text
采集前台应用
  → provide → transform → metadata          （采样 hook，每次采样）
  → 去重：内容没变且未到心跳时间则不上报
  → before_action → action_middle → 发送请求 → after_action   （动作 hook）
```

手动上报和发布灵感没有采样阶段，只经过动作 hook。

## 采样 hook

只在后台同步时运行，作用于采集到的前台状态。

### provide

主动提供状态，例如读取某个工具的运行情况。

- 输入：`null`
- 输出：`null`，或 `{"process_name": "…", "process_title": "…"}`（两个字段都可省略），覆盖当前状态
- 每隔 `interval_ms` 调用一次，期间复用上次结果

### transform

改写或过滤采样结果。

输入：

```json
{
  "process_name": "WeChat.exe",
  "process_title": "张三",
  "screen_locked": false,
  "screen_interactive": true
}
```

输出：

| 输出 | 效果 |
| --- | --- |
| `null` | 不处理 |
| `{"skip": true}` | 本次采样不上报 |
| `{"process_name": "…", "process_title": "…"}` | 改写，字段可省略 |

后一个插件拿到的是前一个改写后的结果。

### metadata

往上报里附加字段。

- 输入：同 `transform`（改写后的值）
- 输出：对象，合并进上报的 `metadata`；多个插件按顺序合并，同名字段后者覆盖前者
- 附加的字段参与去重：内容变化时会立即上报

## 动作 hook

拦截客户端的行为，用法对应常见的 beforeAction / ActionHandlerMiddle / afterAction。

| `action` | 触发时机 | `payload` |
| --- | --- | --- |
| `report_activity` | 后台同步发送一次上报（含心跳） | 上报请求体（即 `POST /api/activity` 的 JSON） |
| `submit_activity` | 在「手动上报」页提交 | 同上 |
| `publish_inspiration` | 发布灵感 | 灵感请求体（见下文） |

执行顺序：

1. `before_action`：所有插件依次执行，可以改写 payload 或取消动作
2. `action_middle`：第一个返回 `result` 的插件接管动作，后面的插件和内置处理都不再执行
3. 内置处理：发送请求（没有被接管时）
4. `after_action`：所有插件依次收到结果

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

### before_action（beforeAction）

输入：

```json
{ "action": "report_activity", "payload": { … } }
```

输出：

| 输出 | 效果 |
| --- | --- |
| `null` | 不处理 |
| `{"payload": { … }}` | 用新的 payload 替换。必须是完整、合法的 payload，否则动作失败 |
| `{"cancel": true, "reason": "…"}` | 取消动作。自动上报跳过这一次；手动上报和发布灵感提示 `<插件 id>: <reason>` |

### action_middle（ActionHandlerMiddle）

在所有 `before_action` 之后、内置处理之前调用，输入同上（最终的 payload）。

| 输出 | 效果 |
| --- | --- |
| `null` | 交给内置处理 |
| `{"result": <任意 JSON>}` | 插件自己处理了这个动作，不再发送内置请求 |

被接管时，`result` 作为动作结果：自动上报视为成功，`result` 记为服务器响应；手动上报和发布灵感把 `result` 返回给界面。

### after_action（afterAction）

动作完成后调用，输出被忽略。

```json
{
  "action": "report_activity",
  "payload": { … },
  "ok": true,
  "result": { "success": true },
  "error": null
}
```

- `result`：服务器返回的 JSON；不是 JSON 时为原始文本；失败时为 `null`
- `error`：失败原因；设备待审核（HTTP 202）时 `ok` 为 `false`，`error` 为提示文字
- 被 `before_action` 取消的动作不会触发 `after_action`

## 示例（Rust）

用 [extism-pdk](https://crates.io/crates/extism-pdk) 编写，编译为 `wasm32-unknown-unknown`：

```toml
[lib]
crate-type = ["cdylib"]

[dependencies]
extism-pdk = "1"
serde_json = "1"
```

```bash
rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown
# 把 target/wasm32-unknown-unknown/release/<名称>.wasm 改名为 plugin.wasm，和 plugin.yaml 一起打成 zip
```

### 转发上报到 Webhook

`plugin.yaml` 见上文，权限为「访问网络」和「读取上报内容」。

```rust
use extism_pdk::*;
use serde_json::Value;

#[plugin_fn]
pub fn after_action(Json(event): Json<Value>) -> FnResult<Json<Value>> {
    if event["ok"] == true {
        let url = config::get("webhook_url")?.expect("webhook_url is set in plugin.yaml");
        let request = HttpRequest::new(&url)
            .with_method("POST")
            .with_header("Content-Type", "application/json");
        http::request::<String>(&request, Some(event.to_string()))?;
    }
    Ok(Json(Value::Null))
}
```

### 隐藏聊天对象，并在使用密码管理器时停止上报

`hooks` 写 `transform` 和 `before_action`，权限为「改写上报」。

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

Extism 也提供 Zig、Go、JavaScript、AssemblyScript 等语言的 PDK，导出同名函数即可。
