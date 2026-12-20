<div align="right">
  <span>[<a href="./README_EN.md">English</a>]</span>
  <span>[<a href="./README.md">简体中文</a>]</span>
</div>

# mint

用 Zig 编写的小型守护程序：把一个程序注册为系统服务，并让它在登录用户的会话里保持运行。

不依赖 Rust 或客户端，可以单独安装。默认用来守护 Waken-Wa Reporter，也能守护任意程序。

| 平台 | 注册为 | 程序运行在 |
| --- | --- | --- |
| Windows | 系统服务（LocalSystem，开机自启） | 当前登录用户的会话 |
| Linux | systemd 用户单元（`graphical-session.target`） | 用户会话 |
| macOS | launchd LaunchAgent | 用户会话 |

- 程序失败退出：等待 `restart_delay_ms` 后重启
- 程序正常退出（例如从托盘退出）：到下次登录前不再拉起
- Windows 上程序已在运行时直接接管，不会重复启动

## 安装

### 1. 下载

从 [Releases](https://github.com/MoYoez/waken-wa-reporter/releases) 下载对应平台的包：

| 平台 | 文件 |
| --- | --- |
| Windows x64 / ARM64 | `mint-<版本>-x86_64-windows.zip` / `mint-<版本>-aarch64-windows.zip` |
| Linux x64 / ARM64 | `mint-<版本>-x86_64-linux.tar.gz` / `mint-<版本>-aarch64-linux.tar.gz` |
| macOS Intel / Apple 芯片 | `mint-<版本>-x86_64-macos.tar.gz` / `mint-<版本>-aarch64-macos.tar.gz` |

包里只有 `mint`（Windows 为 `mint.exe`）、`mint.example.yaml` 和说明文档。

### 2. 放到固定目录并编写配置

解压到一个长期不动的目录。服务会记住 mint 和 `mint.yaml` 的路径，移动后需要重新安装。

把 `mint.example.yaml` 复制为同目录下的 `mint.yaml`，改成要守护的程序：

```yaml
name: waken-wa-reporter
command: 'C:/Program Files/Waken-Wa-Reporter Client/waken-wa-Reporter.exe'
args:
  - --from-autostart
restart_delay_ms: 3000
```

| 字段 | 说明 |
| --- | --- |
| `name` | 服务名，即 Windows 服务名、systemd 单元名或 launchd 标签 |
| `command` | 要守护的程序，写绝对路径，或相对于 `mint.yaml` 的路径 |
| `args` | 启动参数，可省略 |
| `restart_delay_ms` | 失败退出后重启前等待的毫秒数 |

只支持上面这种扁平写法：`key: value`、`args` 下的 `- 项`、`#` 注释。Windows 路径请用单引号或正斜杠。

### 3. 注册服务

**Windows**（以管理员身份打开 PowerShell）：

```powershell
cd C:\Tools\mint
.\mint.exe install
.\mint.exe status
```

**Linux**（普通用户，不需要 sudo；需要 systemd 用户会话，GNOME / KDE 默认支持）：

```bash
cd ~/.local/opt/mint
chmod +x mint
./mint install
./mint status
```

**macOS**：

```bash
cd ~/Applications/mint
xattr -c mint   # 通过浏览器下载时需要，解除隔离标记
./mint install
./mint status
```

`status` 输出 `running`、`stopped` 或 `not-installed`。配置不在 mint 同目录时，在命令后加 `--config <路径>`。

### 4. 卸载

```bash
mint uninstall
```

Windows 需要管理员权限。卸载只移除服务，不会关闭正在运行的程序。

## 与客户端的关系

客户端已内置 mint：在「设置 → 通用 → 后台服务」可以一键开启，Windows 安装包结束时也会询问。已经通过客户端开启时，不要再用同一个 `name` 单独安装。

mint 在你的登录会话里启动完整的客户端，所以[插件](../docs/plugins.md)照常运行：插件目录、环境变量和本机程序（如 Discord）都和手动打开客户端时一样。

## 从源码构建

需要 Zig 0.17.1：

```bash
zig build -Doptimize=ReleaseSmall                          # 本机平台
zig build -Dtarget=x86_64-linux -Doptimize=ReleaseSmall    # 交叉编译
zig build test
```

产物在 `zig-out/bin/`。打包客户端前复制到 `src-tauri/resources/mint/`，CI 会自动完成。
