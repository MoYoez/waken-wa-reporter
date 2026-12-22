import { invoke } from "@tauri-apps/api/core";
import {
  Format,
  cancel as cancelBarcodeScan,
  checkPermissions as checkBarcodeScanPermissions,
  openAppSettings as openBarcodeScanAppSettings,
  requestPermissions as requestBarcodeScanPermissions,
  scan,
} from "@tauri-apps/plugin-barcode-scanner";

import { translate } from "../../i18n";
import { resolveApiErrorMessage } from "../localizedText";
import type {
  ActivityFeedData,
  ActivityPayload,
  ApiResult,
  AndroidPermissionStatus,
  AvailableUpdateInfo,
  ClientCapabilities,
  ClientConfig,
  ExistingReporterConfig,
  ImportedIntegrationConfig,
  InspirationAssetUploadResult,
  InspirationEntry,
  InspirationEntryCreateInput,
  InspirationEntryListResponse,
  PlatformSelfTestResult,
  RealtimeReporterSnapshot,
  PluginInfo,
  UpdateChannel,
} from "../../types";
import { invokeApi } from "./invoke";

export async function getClientCapabilities(): Promise<ApiResult<ClientCapabilities>> {
  return invokeApi("get_client_capabilities");
}

export async function submitActivityReport(
  config: ClientConfig,
  payload: ActivityPayload,
): Promise<ApiResult<Record<string, unknown>>> {
  return invokeApi("submit_activity_report", { config, payload });
}

export async function getPublicActivityFeed(
  config: ClientConfig,
): Promise<ApiResult<ActivityFeedData>> {
  return invokeApi("get_public_activity_feed", { config });
}

export async function listInspirationEntries(
  config: ClientConfig,
  options?: { limit?: number; offset?: number },
): Promise<ApiResult<InspirationEntryListResponse>> {
  return invokeApi("list_inspiration_entries", {
    config,
    limit: options?.limit,
    offset: options?.offset,
  });
}

export async function probeConnectivity(
  config: ClientConfig,
): Promise<ApiResult<Record<string, unknown>>> {
  return invokeApi("probe_connectivity", { config });
}

export interface ReporterAuthorizationStart {
  requestCode: string;
  userCode: string;
  authorizeUrl: string;
  expiresAt: string;
  interval: number;
}

export interface ReporterAuthorizationExchange {
  status: "pending" | "approved";
  apiKey?: string;
  endpoint?: string;
  deviceName?: string;
  generatedHashKey?: string;
}

export async function startReporterAuthorization(
  config: ClientConfig,
  deviceType: string,
  clientName: string,
): Promise<ApiResult<ReporterAuthorizationStart>> {
  return invokeApi("start_reporter_authorization", { config, deviceType, clientName });
}

export async function exchangeReporterAuthorization(
  config: ClientConfig,
  requestCode: string,
): Promise<ApiResult<ReporterAuthorizationExchange>> {
  return invokeApi("exchange_reporter_authorization", { config, requestCode });
}

export async function createInspirationEntry(
  config: ClientConfig,
  input: InspirationEntryCreateInput,
): Promise<ApiResult<InspirationEntry>> {
  return invokeApi("create_inspiration_entry", { config, input });
}

export async function uploadInspirationAsset(
  config: ClientConfig,
  imageDataUrl: string,
): Promise<ApiResult<InspirationAssetUploadResult>> {
  return invokeApi("upload_inspiration_asset", { config, imageDataUrl });
}

export async function parseImportedIntegrationConfig(
  input: string,
): Promise<ImportedIntegrationConfig> {
  const result = await invokeApi<ImportedIntegrationConfig>(
    "parse_imported_integration_config",
    { input },
  );

  if (!result.success || !result.data) {
    throw new Error(
      resolveApiErrorMessage(
        result.error,
        translate,
        translate("connectionPanel.notify.importFailedDetail"),
      ),
    );
  }

  return result.data;
}

export async function scanImportQrCode(): Promise<string | null> {
  try {
    const permissionState = await checkBarcodeScanPermissions();
    if (permissionState !== "granted") {
      const requestedState = await requestBarcodeScanPermissions();
      if (requestedState !== "granted") {
        await openBarcodeScanAppSettings();
        return null;
      }
    }

    const result = await scan({
      cameraDirection: "back",
      formats: [Format.QRCode],
      windowed: true,
    });

    return result.content.trim() || null;
  } catch (error) {
    const message = error instanceof Error
      ? error.message
      : typeof error === "string"
        ? error
        : "";

    if (message.toLowerCase().includes("cancel")) {
      return null;
    }

    throw new Error(message || translate("connectionPanel.notify.qrScanFailedDetail"));
  }
}

export async function cancelImportQrCodeScan(): Promise<void> {
  try {
    await cancelBarcodeScan();
  } catch {
    // Ignore cancel errors so the mobile overlay can close cleanly.
  }
}

export async function startRealtimeReporter(
  config: ClientConfig,
): Promise<ApiResult<RealtimeReporterSnapshot>> {
  return invokeApi("start_realtime_reporter", { config });
}

export async function stopRealtimeReporter(): Promise<ApiResult<RealtimeReporterSnapshot>> {
  return invokeApi("stop_realtime_reporter");
}

export async function getRealtimeReporterSnapshot(
  restore?: "launch" | "resume",
): Promise<ApiResult<RealtimeReporterSnapshot>> {
  return invokeApi("get_realtime_reporter_snapshot", { restore });
}

export async function runPlatformSelfTest(): Promise<ApiResult<PlatformSelfTestResult>> {
  return invokeApi("run_platform_self_test");
}

export async function requestAccessibilityPermission(): Promise<ApiResult<boolean>> {
  return invokeApi("request_accessibility_permission");
}

export async function requestAndroidUsageAccess(): Promise<ApiResult<boolean>> {
  return invokeApi("request_android_usage_access");
}

export async function requestAndroidNotificationAccess(): Promise<ApiResult<boolean>> {
  return invokeApi("request_android_notification_access");
}

export async function openAndroidBatterySettings(): Promise<ApiResult<boolean>> {
  return invokeApi("open_android_battery_settings");
}

export async function openAndroidReporterNotificationSettings(): Promise<ApiResult<boolean>> {
  return invokeApi("open_android_reporter_notification_settings");
}

export async function getAndroidPermissionStatus(): Promise<ApiResult<AndroidPermissionStatus>> {
  return invokeApi("get_android_permission_status");
}

export async function discoverExistingReporterConfig(): Promise<ApiResult<ExistingReporterConfig>> {
  return invokeApi("discover_existing_reporter_config");
}

export async function listPlugins(): Promise<ApiResult<PluginInfo[]>> {
  return invokeApi("list_plugins");
}

export async function inspectPlugin(fileName: string, bytes: number[]): Promise<ApiResult<PluginInfo>> {
  return invokeApi("inspect_plugin", { fileName, bytes });
}

export async function downloadPlugin(url: string): Promise<ApiResult<number[]>> {
  return invokeApi("download_plugin", { url });
}

export interface DroppedPluginFile {
  fileName: string;
  bytes: number[];
}

export async function readDroppedPluginFile(path: string): Promise<ApiResult<DroppedPluginFile>> {
  return invokeApi("read_dropped_plugin_file", { path });
}

export async function installPlugin(fileName: string, bytes: number[]): Promise<ApiResult<PluginInfo[]>> {
  return invokeApi("install_plugin", { fileName, bytes });
}

export async function uninstallPlugin(id: string): Promise<ApiResult<PluginInfo[]>> {
  return invokeApi("uninstall_plugin", { id });
}

export async function setPluginEnabled(id: string, enabled: boolean): Promise<ApiResult<PluginInfo[]>> {
  return invokeApi("set_plugin_enabled", { id, enabled });
}

export async function setPluginSettings(
  id: string,
  values: Record<string, unknown>,
): Promise<ApiResult<PluginInfo[]>> {
  return invokeApi("set_plugin_settings", { id, values });
}

/** IPC Bridge: sends a request to the plugin's `on_message` and returns its response. */
export async function pluginBridgeCall(id: string, message: unknown): Promise<ApiResult<unknown>> {
  return invokeApi("plugin_bridge_call", { id, message });
}

export async function openPluginsDir(): Promise<ApiResult<PluginInfo[]>> {
  return invokeApi("open_plugins_dir");
}

export async function openDevtools(): Promise<ApiResult<boolean>> {
  return invokeApi("open_devtools");
}

export async function closeDevtools(): Promise<ApiResult<boolean>> {
  return invokeApi("close_devtools");
}

export async function toggleDevtools(): Promise<ApiResult<boolean>> {
  return invokeApi("toggle_devtools");
}

export async function checkAppUpdate(
  channel: UpdateChannel,
): Promise<ApiResult<AvailableUpdateInfo>> {
  return invokeApi("check_app_update", { channel });
}

export async function installAppUpdate(
  channel: UpdateChannel,
): Promise<ApiResult<string | null>> {
  return invokeApi("install_app_update", { channel });
}

export async function restartApp(): Promise<void> {
  await invoke("restart_app");
}
