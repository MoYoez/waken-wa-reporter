<div align="center">

# mint

**不需要客户端的最小化 Waken-Wa 上报程序**

[English](./README_EN.md) · 中文

</div>

一个可执行文件加一份 `mint.yaml`，向 Waken-Wa 上报当前在用的应用；没有桌面的服务器可以上报一条固定状态。不带界面，也不依赖 Waken-Wa Reporter 客户端，可以注册成系统服务开机运行。

## 下载

在 [Releases](https://github.com/Waken-Wa/waken-wa-reporter/releases) 下载 `mint-<版本>-<平台>`：

| 平台 | 文件 |
| --- | --- |
| Windows x64 / ARM64 | `x86_64-windows.zip` / `aarch64-windows.zip` |
| Linux x64 / ARM64（glibc） | `x86_64-linux-gnu.tar.gz` / `aarch64-linux-gnu.tar.gz` |
| macOS Intel / Apple 芯片 | `x86_64-macos.tar.gz` / `aarch64-macos.tar.gz` |

包里有 `mint`（Windows 为 `mint.exe`）、`mint.example.yaml` 和说明。

## 快速开始

1. 解压，把 `mint.example.yaml` 复制成同目录下的 `mint.yaml`。
2. 运行 `mint key`，把输出填到 `device_key`。
3. 在 Waken-Wa 后台创建 API Token，填好 `base_url`、`token` 和 `device`。
4. 运行 `mint run`，网站上出现这台设备后按 `Ctrl+C` 退出。
5. 运行 `mint install`，以后开机自动运行。

## 配置

`mint.yaml` 只用顶层的 `键: 值`，`#` 后是注释。值里有 `#` 或首尾空格时用单引号包起来。

| 键 | 说明 |
| --- | --- |
| `name` | 服务名，`install`、`uninstall`、`status` 用它找服务 |
| `base_url` | 站点地址，`http://` 或 `https://` 开头 |
| `token` | 后台创建的 API Token |
| `device` | 网站上显示的设备名 |
| `device_key` | 设备标识，用 `mint key` 生成；换了等于新设备 |
| `device_type` | `desktop`、`tablet` 或 `mobile` |
| `mode` | `foreground` 上报前台应用，`static` 上报固定状态 |
| `interval_seconds` | 采样间隔（秒） |
| `heartbeat_seconds` | 状态没变时，隔多久重发一次（秒），不能小于采样间隔 |
| `window_title` | 仅 `foreground`：是否同时上报窗口标题，`true` 或 `false` |
| `status_name` | 仅 `static`：显示为应用名的文字 |
| `status_title` | 仅 `static`，可不填：显示在下一行的说明 |

除了只属于另一种模式的键和 `status_title`，其余都必须填。配置有误时 mint 直接报错退出。

## 上报什么

**`foreground`**，需要有人登录的桌面会话：

- **Windows**：前台窗口的程序名（如 `Code.exe`）和窗口标题。少数受保护的系统进程读不到，在前台时这次不报。
- **Linux**：X11 会话和 XWayland 窗口，需要 `libX11.so.6` 和 `DISPLAY`。程序名取自 `/proc/<pid>/comm`，标题取自 `_NET_WM_NAME`。纯 Wayland 窗口读不到。
- **macOS**：最前面窗口所属的应用名。读窗口标题需要「屏幕录制」权限，所以不报标题。

**`static`**：每次上报配置里的 `status_name` 和 `status_title`，适合服务器或 NAS。

规则：

- 每 `interval_seconds` 采样一次。状态变了立即上报；没变时每 `heartbeat_seconds` 重发一次。
- 请求和客户端相同：`POST /api/activity`，`push_mode` 为 `realtime`。
- 站点返回 `202` 时，设备在等后台审核，mint 照常继续。
- 返回 `400`、`401`、`403` 或 `404` 说明配置有误（地址或 Token 不对），mint 报错退出。
- 网络错误和其他状态码会在下次采样时重试。

## 作为服务运行

```text
mint install    注册并启动服务
mint uninstall  停止并移除服务
mint status     输出 not-installed、running 或 stopped
mint run        在当前终端上报，Ctrl+C 退出
mint key        输出一个新的 device_key
```

除 `key` 外都可加 `--config <路径>`，默认读取可执行文件旁边的 `mint.yaml`。服务里记的是 mint 和配置文件的绝对路径，移动文件后要重新 `install`。

| 系统 | 方式 | 说明 |
| --- | --- | --- |
| Windows | 系统服务 | 在管理员终端运行 `install`。`foreground` 模式由服务在登录用户的会话里启动 `mint run`，退出后 10 秒重启；`static` 模式由服务直接上报，开机不用登录 |
| Linux | systemd 用户单元 | 写到 `~/.config/systemd/user/<name>.service`。`foreground` 跟随图形会话，桌面环境要把 `DISPLAY` 导入 systemd 用户实例（GNOME、KDE 默认会）。`static` 挂在 `default.target`，要开机不登录也运行，执行一次 `loginctl enable-linger $USER` |
| macOS | LaunchAgent | 写到 `~/Library/LaunchAgents/<name>.plist`，登录后运行，日志在 `~/Library/Logs/<name>.log` |

## 从源码构建

需要 [Zig](https://ziglang.org/download/) 0.17.1：

```bash
zig build test
zig build -Doptimize=ReleaseSmall
```

交叉编译用 `-Dtarget=`。Linux 目标要带 `-gnu`，因为 mint 运行时通过 glibc 加载 libX11，例如 `-Dtarget=x86_64-linux-gnu`。
