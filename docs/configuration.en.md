<div align="right">
  <span>[<a href="./configuration.en.md">English</a>]</span>
  <span>[<a href="./configuration.md">简体中文</a>]</span>
</div>

# Configuration and Usage

## First-Time Setup

On first launch, the app walks through onboarding. You can:

- Enter the site URL, API token, device name, and related settings manually
- Paste the quick-connect payload copied from the backend in Base64 or JSON form
- Import an existing local `waken-wa-reporter` config

After setup, the main areas are:

| Page | Description |
| --- | --- |
| Overview | Shows the current activity, connection info, and recent sync; starts or stops background sync |
| Inspiration | Write and publish content to Waken-Wa |
| Manual | Manually submit the current activity |
| Logs | Inspect automatic reporting logs and the payload of each entry |
| Settings | Manage connection, sync, general options, plugins, and about |

On desktop, the sidebar collapses to an icon rail; hover an icon to see the page name.

## Realtime Background Sync

Background sync can be enabled in Settings. The client periodically captures the current foreground app and, on supported platforms, adds media info before sending activity data to:

```text
{baseUrl}/api/activity
```

The current default values are:

- Poll interval: `30000ms`
- Heartbeat interval: `60000ms`

Notes:

- Polling must be at least `1000ms`
- Heartbeat may be set to `0`
- If "auto-start background sync on launch" is enabled, sync starts automatically next time the app opens

On 64-bit Windows, choose **NetEase playback source** under **Settings → Sync**. This setting applies when media reporting is enabled.

- **Follow Windows** (default) uses the current Windows media session.
- **Native only (fill in progress)** uses the native session when Windows selects NetEase and fills in missing playback position and duration.
- **InfLink-rs SMTC only** uses the plugin session tagged with a `NCM-{ID}` genre when Windows selects NetEase. [InfLink-rs documentation](https://github.com/apoint123/inflink-rs#支持上传到-smtc-的信息)

If the selected session is unavailable, Reporter skips the NetEase media sample and logs the reason. On upgrade, the previous NetEase native SMTC switch, if enabled, becomes **Native only**. Restart any running background sync after saving to apply the setting.

### Android background reporting

Save your connection settings and start realtime sync. A separate process keeps sampling when the app window closes. If Android re-creates the service after reclaiming the process, it reloads your saved settings and samples the current activity. A manual pause stays in effect until you resume, even with auto-start enabled.

- Allow notifications under **Settings → Notifications** to pause from the notification drawer. Turn off **Notification details** to hide the current app or window title.
- If reports are delayed while locked, open battery settings from the same screen and choose **Don’t optimize** for this app. On Xiaomi, also check **Background autostart** and **Battery saver → No restrictions**. These settings may increase battery use.
- Keep a nonzero heartbeat interval to check connectivity on the server when activity stays the same. Network outages and idle modes can delay heartbeats. The reporter checks activity when connectivity returns, idle mode ends, the screen turns on or off, or the device unlocks. It sends a report when activity changes or a heartbeat is due.

On Android 14 and later, a `specialUse` foreground service monitors device activity while reporting is enabled. Android 15’s six-hour `dataSync` budget does not apply. Android can still restrict network access or delay service recovery, so uninterrupted reporting is not guaranteed. Reopen the app after a force stop.

## Background Service

On desktop, turn on **Settings → General → Background service**. The bundled [mint](../mint/README_EN.md) watchdog then keeps the client running as a system service:

- Starts the client after login and restarts it after a crash or forced quit
- Quitting from the tray stops it until the next login
- On Windows it is a system service, and installing or removing it needs administrator approval; the installer also offers it at the end of setup
- On Linux it is a systemd user unit, on macOS a LaunchAgent

The run config lives in `mint.yaml` (the client writes it to the app config directory, the Windows installer to the install directory).

## Device Pending Approval

When the site does not auto-accept new devices and the current device has not been approved yet, the backend may return HTTP `202`. In that case, the client will:

- Record the pending state in the sync log
- Show the pending approval hint and `approvalUrl` in the UI
- Keep the sync runtime alive and recover automatically after approval

## Plugins

On desktop, turn on **Plugins** under **Settings → Extensions** to install WASM plugins that extend reporting, intercept actions, and customize the interface. See [`docs/plugins.en.md`](./plugins.en.md).

AI agent status and Discord status are now official plugins. Download them from [Releases](https://github.com/MoYoez/waken-wa-reporter/releases); see [`wasm-plugins/README_EN.md`](../wasm-plugins/README_EN.md). Their settings from older versions are not migrated; enter them again in the plugin settings.

## Local State and Config Files

- App state is stored as `client-state.json` in the system app config directory
- The client can import an existing CLI reporter config from `waken-wa/config.json` in the user config directory

## Notes

- On macOS, if the app cannot be opened normally, try `xattr -c <AppName>`
- Desktop builds are designed to stay in the background; closing the main window minimizes the app to the system tray
