<div align="right">
  <span>[<a href="./development.en.md">English</a>]</span>
  <span>[<a href="./development.md">简体中文</a>]</span>
</div>

# 开发与构建

## 环境要求

- [Node.js](https://nodejs.org/) 20+
- [pnpm](https://pnpm.io/) 9+
- [Rust](https://www.rust-lang.org/tools/install) stable
- [Zig](https://ziglang.org/download/) 0.17.1（构建 mint 时需要）

macOS 的“正在播放”适配器会在 `pnpm tauri dev` / `pnpm tauri build` 时自动准备，无需手动安装 `nowplaying-cli`。

如果需要手动刷新资源，可以运行：

```bash
pnpm prepare:mediaremote-adapter
```

Linux 建议安装：

```bash
# X11 前台窗口读取
sudo apt install x11-utils

# MPRIS 媒体信息读取
sudo apt install playerctl
```

## 本地开发

安装依赖：

```bash
pnpm install
```

> pnpm 默认会阻止依赖的构建脚本。本项目在 [`pnpm-workspace.yaml`](../pnpm-workspace.yaml)（pnpm 10+）与 [`package.json`](../package.json) 的 `pnpm.onlyBuiltDependencies`（pnpm 9，CI 使用）中均放行了 `core-js` 与 `esbuild`。首次安装若仍提示 `ERR_PNPM_IGNORED_BUILDS`，执行一次 `pnpm approve-builds --all` 运行其构建脚本即可。

启动桌面开发环境：

```bash
pnpm tauri dev
```

仅启动前端开发服务器：

```bash
pnpm dev
```

## 移动端开发

### Android

```bash
pnpm tauri android init --ci
pnpm tauri android dev
```

如果 Android 设备需要通过 Clash TUN、虚拟网卡或指定局域网网卡访问开发服务器，用 `--host` 绑定到该网卡 IP：

```bash
pnpm tauri android dev --host 192.168.31.10
```

这里的 `192.168.31.10` 替换为电脑在目标网卡上的地址。Tauri 会把它传给 `TAURI_DEV_HOST`，Vite 会同时用它配置 dev server 和 HMR。

如果初始化失败并提示 `Android NDK not found`，请先在 Android Studio 的 SDK Manager 安装 NDK，并设置 `NDK_HOME` 后重试。

### iOS

iOS 需在 `macOS + Xcode` 环境中执行：

```bash
pnpm tauri ios init --ci
pnpm tauri ios dev
pnpm tauri ios build
```

## 构建

构建桌面应用：

```bash
pnpm tauri build
```

构建前端静态资源：

```bash
pnpm build
```

构建产物默认位于：

```text
src-tauri/target/release/bundle/
```

## mint

`mint/` 是用 Zig 编写的最小化上报程序，独立于客户端发布，不打进安装包：

```bash
cd mint
zig build test
zig build -Doptimize=ReleaseSmall
```

交叉编译用 `-Dtarget=`。Linux 目标要带 `-gnu`，因为 mint 运行时通过 glibc 加载 libX11，例如 `-Dtarget=x86_64-linux-gnu`。详见 [`mint/README.md`](../mint/README.md)。

## 官方插件（plugin-market）

官方 WASM 插件（AI Agent 状态、Discord 状态及网站卡片示例）已独立维护在 [Waken-Wa/plugin-market](https://github.com/Waken-Wa/plugin-market)：

```bash
rustup target add wasm32-wasip1
bash package.sh
```

产物在 `dist/`。开发调试时可以把 `dist/<id>/` 文件夹直接放进插件目录，修改后会自动热重载。插件开发见 [`docs/plugins.md`](./plugins.md)。

## CI

仓库中的 [`.github/workflows/tauri-ci.yml`](../.github/workflows/tauri-ci.yml) 会执行基础检查，并产出：

- Windows 安装包
- macOS DMG（Apple 芯片，由 [`scripts/build-macos-on-linux.sh`](../scripts/build-macos-on-linux.sh) 在 Linux runner 上构建，需要安装 clang、lld 和 xorriso）
- Linux AppImage / deb
- Android 构建产物
