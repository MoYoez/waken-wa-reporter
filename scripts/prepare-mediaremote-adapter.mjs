#!/usr/bin/env node

import { spawnSync } from "node:child_process";
import {
  cpSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const REPO_URL = "https://github.com/ungive/mediaremote-adapter.git";
const REPO_TAG = "v0.7.5";
const REPO_COMMIT = "cc5d90aa0b633acc34a8c44197b5fcb309958935";
const VERSION_SIGNATURE = `${REPO_URL}@${REPO_TAG}#${REPO_COMMIT}`;

const scriptDir = dirname(fileURLToPath(import.meta.url));
const repoRoot = resolve(scriptDir, "..");
const tauriRoot = join(repoRoot, "src-tauri");
const cacheRoot = join(tauriRoot, ".cache", "mediaremote-adapter");
const sourceRoot = join(cacheRoot, "source");
const buildRoot = join(cacheRoot, "build");
const resourceRoot = join(tauriRoot, "resources", "mediaremote-adapter");
const versionFile = join(resourceRoot, ".source-version");
const scriptPath = join(resourceRoot, "mediaremote-adapter.pl");
const frameworkDir = join(resourceRoot, "MediaRemoteAdapter.framework");
const frameworkBinary = join(frameworkDir, "MediaRemoteAdapter");

function run(program, args, options = {}) {
  const result = spawnSync(program, args, {
    cwd: options.cwd ?? repoRoot,
    encoding: "utf8",
    stdio: options.capture ? ["ignore", "pipe", "pipe"] : "inherit",
  });

  if (result.error) {
    throw new Error(`${program} 执行失败：${result.error.message}`);
  }

  if (result.status !== 0) {
    const stderr = (result.stderr ?? "").trim();
    const stdout = (result.stdout ?? "").trim();
    const detail = stderr || stdout || `exit code ${result.status}`;
    throw new Error(`${program} 执行失败：${detail}`);
  }

  return result.stdout ?? "";
}

function ensureDirectory(path) {
  mkdirSync(path, { recursive: true });
}

function isPrepared() {
  return (
    existsSync(scriptPath) &&
    existsSync(frameworkBinary) &&
    existsSync(versionFile) &&
    readFileSync(versionFile, "utf8").trim() === VERSION_SIGNATURE
  );
}

function ensureSourceCheckout() {
  const headPath = join(sourceRoot, ".git", "HEAD");
  if (existsSync(headPath)) {
    const currentHead = run("git", ["-C", sourceRoot, "rev-parse", "HEAD"], {
      capture: true,
    }).trim();
    if (currentHead === REPO_COMMIT) {
      return;
    }
  }

  rmSync(sourceRoot, { recursive: true, force: true });
  ensureDirectory(cacheRoot);
  run(
    "git",
    ["clone", "--depth", "1", "--branch", REPO_TAG, REPO_URL, sourceRoot],
  );

  const currentHead = run("git", ["-C", sourceRoot, "rev-parse", "HEAD"], {
    capture: true,
  }).trim();
  if (currentHead !== REPO_COMMIT) {
    throw new Error(
      `mediaremote-adapter 版本不匹配：当前 ${currentHead}，期望 ${REPO_COMMIT}`,
    );
  }
}

function buildAdapter() {
  ensureDirectory(buildRoot);
  run("cmake", ["-S", sourceRoot, "-B", buildRoot]);
  run("cmake", ["--build", buildRoot, "--target", "MediaRemoteAdapter"]);
}

/** Builds the framework on Linux against the macOS SDK in SDKROOT (Apple Silicon only). */
function crossBuildAdapter() {
  const framework = join(buildRoot, "MediaRemoteAdapter.framework");
  const sources = ["adapter", "private", "utility"].flatMap((dir) =>
    readdirSync(join(sourceRoot, "src", dir))
      .filter((name) => name.endsWith(".m"))
      .map((name) => join(sourceRoot, "src", dir, name)),
  );
  ensureDirectory(join(framework, "Resources"));
  run("clang", [
    "--target=arm64-apple-macos11.0",
    "-isysroot",
    process.env.SDKROOT,
    "-fuse-ld=lld",
    "-dynamiclib",
    "-O2",
    "-fobjc-arc",
    "-fvisibility=default",
    "-I",
    join(sourceRoot, "include"),
    "-I",
    join(sourceRoot, "src"),
    ...["Foundation", "AppKit", "JavaScriptCore", "UniformTypeIdentifiers"].flatMap(
      (name) => ["-framework", name],
    ),
    "-install_name",
    "@rpath/MediaRemoteAdapter.framework/MediaRemoteAdapter",
    "-o",
    join(framework, "MediaRemoteAdapter"),
    ...sources,
  ]);
  writeFileSync(
    join(framework, "Resources", "Info.plist"),
    `<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleExecutable</key>
	<string>MediaRemoteAdapter</string>
	<key>CFBundleIdentifier</key>
	<string>com.vandenbe.MediaRemoteAdapter</string>
	<key>CFBundleInfoDictionaryVersion</key>
	<string>6.0</string>
	<key>CFBundleName</key>
	<string>MediaRemoteAdapter</string>
	<key>CFBundlePackageType</key>
	<string>FMWK</string>
	<key>CFBundleVersion</key>
	<string>0.1.0</string>
	<key>CFBundleShortVersionString</key>
	<string>0.1</string>
</dict>
</plist>
`,
  );
}

function refreshBundleResources() {
  ensureDirectory(resourceRoot);
  rmSync(scriptPath, { force: true });
  rmSync(frameworkDir, { recursive: true, force: true });
  rmSync(versionFile, { force: true });

  cpSync(join(sourceRoot, "bin", "mediaremote-adapter.pl"), scriptPath);
  cpSync(join(buildRoot, "MediaRemoteAdapter.framework"), frameworkDir, {
    recursive: true,
  });
  writeFileSync(versionFile, `${VERSION_SIGNATURE}\n`, "utf8");
}

function main() {
  // scripts/build-macos-on-linux.sh sets SDKROOT; other Linux and Windows builds do not need this.
  const cross = process.platform === "linux" && process.env.SDKROOT;
  if (process.platform !== "darwin" && !cross) {
    return;
  }

  if (isPrepared()) {
    return;
  }

  ensureSourceCheckout();
  if (cross) {
    crossBuildAdapter();
  } else {
    buildAdapter();
  }
  refreshBundleResources();
}

try {
  main();
} catch (error) {
  console.error(
    `[mediaremote-adapter] ${error instanceof Error ? error.message : String(error)}`,
  );
  process.exit(1);
}
