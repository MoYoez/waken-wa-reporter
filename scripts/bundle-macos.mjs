#!/usr/bin/env node
// Puts the cross-compiled macOS binary into the same .app, .app.tar.gz and .dmg that
// Tauri's bundler makes on macOS. Usage: bundle-macos.mjs <release directory>

import { spawnSync } from "node:child_process";
import { copyFileSync, cpSync, mkdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const BINARY = "waken-wa-Reporter";

const releaseDir = resolve(process.argv[2]);
const tauriRoot = resolve(import.meta.dirname, "..", "src-tauri");
const config = JSON.parse(readFileSync(join(tauriRoot, "tauri.conf.json"), "utf8"));
const { productName, version, identifier } = config;
const schemes = config.plugins["deep-link"].desktop.schemes;

function run(program, args, cwd) {
  const { status, error } = spawnSync(program, args, { cwd, stdio: "inherit" });
  if (error) throw error;
  if (status !== 0) throw new Error(`${program} exited with ${status}`);
}

const macosDir = join(releaseDir, "bundle", "macos");
const appName = `${productName}.app`;
const app = join(macosDir, appName);
const contents = join(app, "Contents");
rmSync(join(releaseDir, "bundle"), { recursive: true, force: true });
mkdirSync(join(contents, "MacOS"), { recursive: true });
mkdirSync(join(contents, "Resources"));

copyFileSync(join(releaseDir, BINARY), join(contents, "MacOS", BINARY));
copyFileSync(join(tauriRoot, "icons", "icon.icns"), join(contents, "Resources", "icon.icns"));
for (const resource of config.bundle.resources) {
  cpSync(join(tauriRoot, resource), join(contents, "Resources", resource), { recursive: true });
}
writeFileSync(
  join(contents, "Info.plist"),
  `<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleDevelopmentRegion</key>
	<string>English</string>
	<key>CFBundleDisplayName</key>
	<string>${productName}</string>
	<key>CFBundleExecutable</key>
	<string>${BINARY}</string>
	<key>CFBundleIconFile</key>
	<string>icon.icns</string>
	<key>CFBundleIdentifier</key>
	<string>${identifier}</string>
	<key>CFBundleInfoDictionaryVersion</key>
	<string>6.0</string>
	<key>CFBundleName</key>
	<string>${productName}</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleShortVersionString</key>
	<string>${version}</string>
	<key>CFBundleVersion</key>
	<string>${version}</string>
	<key>CSResourcesFileMapped</key>
	<true/>
	<key>LSMinimumSystemVersion</key>
	<string>${process.env.MACOSX_DEPLOYMENT_TARGET}</string>
	<key>CFBundleURLTypes</key>
	<array>
		<dict>
			<key>CFBundleURLSchemes</key>
			<array>
${schemes.map((scheme) => `\t\t\t\t<string>${scheme}</string>`).join("\n")}
			</array>
			<key>CFBundleURLName</key>
			<string>${identifier} ${schemes[0]}</string>
			<key>CFBundleTypeRole</key>
			<string>Editor</string>
		</dict>
	</array>
	<key>LSRequiresCarbon</key>
	<true/>
	<key>NSHighResolutionCapable</key>
	<true/>
</dict>
</plist>
`,
);

run("tar", ["--owner=0", "--group=0", "-czf", `${appName}.tar.gz`, appName], macosDir);
// Writes the .sig file for the updater with TAURI_SIGNING_PRIVATE_KEY.
run("pnpm", ["tauri", "signer", "sign", join(macosDir, `${appName}.tar.gz`)], tauriRoot);

// macOS opens an ISO 9660 image with Rock Ridge names like any other .dmg.
const dmgDir = join(releaseDir, "bundle", "dmg");
const stage = join(dmgDir, "stage");
mkdirSync(stage, { recursive: true });
cpSync(app, join(stage, appName), { recursive: true });
symlinkSync("/Applications", join(stage, "Applications"));
run("xorriso", [
  "-as", "mkisofs",
  // -R keeps the file modes; -r would make the installed app read-only for the updater.
  "-D", "-l", "-R", "-uid", "0", "-gid", "0", "-no-pad",
  "-V", productName.slice(0, 32),
  "-o", join(dmgDir, `${productName}_${version}_aarch64.dmg`),
  stage,
]);
rmSync(stage, { recursive: true });
