export type DeviceType = "desktop" | "tablet" | "mobile";

export type PushMode = "realtime" | "active";

export type PerformanceMode = "realtime" | "balanced" | "powersave" | "custom";

export type NeteaseMediaSource = "system" | "native" | "inflink";

export type UpdateChannel = "stable" | "nightly";

export interface AvailableUpdateInfo {
  available: boolean;
  channel: UpdateChannel;
  version?: string | null;
  notes?: string | null;
  pubDate?: string | null;
}

export interface PerformancePresetValues {
  pollIntervalMs: number;
  heartbeatIntervalMs: number;
}

export const PERFORMANCE_PRESETS: Record<
  Exclude<PerformanceMode, "custom">,
  PerformancePresetValues
> = {
  realtime: { pollIntervalMs: 1_000, heartbeatIntervalMs: 60_000 },
  balanced: { pollIntervalMs: 30_000, heartbeatIntervalMs: 60_000 },
  powersave: { pollIntervalMs: 60_000, heartbeatIntervalMs: 120_000 },
};

export interface ClientCapabilities {
  realtimeReporter: boolean;
  neteaseNativeSmtc: boolean;
  tray: boolean;
  platformSelfTest: boolean;
  plugins: boolean;
  /** The user can open the plugin folder and drop packages onto the window. */
  pluginFolder: boolean;
  autostart: boolean;
  qrImport: boolean;
  persistentNotification: boolean;
  updater: boolean;
  devtools: boolean;
}

export interface ClientConfig {
  baseUrl: string;
  apiToken: string;
  generatedHashKey: string;
  useSystemProxy: boolean;
  proxyUrl: string;
  device: string;
  deviceType: DeviceType;
  pushMode: PushMode;
  pollIntervalMs: number;
  heartbeatIntervalMs: number;
  performanceMode: PerformanceMode;
  reporterMetadataJson: string;
  reporterEnabled: boolean;
  reportForegroundApp: boolean;
  reportWindowTitle: boolean;
  reportMedia: boolean;
  reportPlaySource: boolean;
  reportMediaArtwork: boolean;
  reportPlaybackAppIcon: boolean;
  reportMediaGenre: boolean;
  neteaseMediaSource: NeteaseMediaSource;
  mediaPlaySourceRules: MediaPlaySourceRule[];
  launchOnStartup: boolean;
  pluginsEnabled: boolean;
  devtoolsEnabled: boolean;
  updateChannel: UpdateChannel;
  androidReporterNotificationEnabled: boolean;
}

export type MediaPlaySourceRuleAction = "block" | "rename";

export interface MediaPlaySourceRule {
  source: string;
  action?: MediaPlaySourceRuleAction;
  displayName?: string;
  default?: boolean;
}

export interface ActivityMedia {
  title: string;
  singer?: string;
  artist?: string;
  album?: string;
  coverDataUrl?: string;
  coverUrl?: string;
  appIconDataUrl?: string;
  appIconUrl?: string;
  status?: "playing" | "paused" | "stopped";
  isPlaying?: boolean;
  isPaused?: boolean;
  positionMs?: number;
  durationMs?: number;
  timestamps?: {
    start?: number | string;
    end?: number | string;
  };
  reportedAt?: number | string;
}

export interface ActivityMetadata extends Record<string, unknown> {
  source?: string;
  play_source?: string;
  play_source_name?: string;
  media?: ActivityMedia;
}

export interface ActivityPayload {
  generatedHashKey: string;
  process_name: string;
  device?: string;
  process_title?: string;
  persist_minutes?: number;
  battery_level?: number;
  is_charging?: boolean;
  device_type?: DeviceType;
  push_mode?: PushMode;
  metadata?: ActivityMetadata;
}

export interface ActivityFeedItem {
  id?: number | string;
  device?: string;
  processName?: string;
  processTitle?: string | null;
  screenLocked?: boolean;
  screenInteractive?: boolean;
  statusText?: string;
  startedAt?: string;
  updatedAt?: string;
  endedAt?: string | null;
  metadata?: Record<string, unknown> | null;
}

export interface ActivityFeedData {
  activeStatuses: ActivityFeedItem[];
  recentActivities: ActivityFeedItem[];
}

export interface InspirationEntry {
  id: number;
  title: string | null;
  content: string;
  contentLexical?: string | null;
  imageDataUrl?: string | null;
  statusSnapshot?: string | null;
  createdAt: string;
  updatedAt?: string;
}

export interface PaginationMeta {
  limit: number;
  offset: number;
  total: number;
}

export interface InspirationEntryListResponse {
  data: InspirationEntry[];
  pagination?: PaginationMeta;
}

export interface InspirationEntryCreateInput {
  title: string;
  content: string;
  contentLexical?: string;
  imageDataUrl?: string;
  generatedHashKey?: string;
  attachCurrentStatus?: boolean;
  preComputedStatusSnapshot?: string;
  attachStatusDeviceHash?: string;
  attachStatusActivityKey?: string;
  attachStatusIncludeDeviceInfo?: boolean;
}

export interface InspirationAssetUploadResult {
  publicKey: string;
  url: string;
}

export interface ApiError {
  status: number;
  message: string;
  code?: string | null;
  params?: Record<string, unknown> | null;
  details?: unknown;
}

export interface ApiResult<T> {
  success: boolean;
  status: number;
  data?: T;
  error?: ApiError;
}

export interface PendingApprovalInfo {
  message: string;
  approvalUrl?: string | null;
}

export interface RecentPreset {
  process_name: string;
  process_title?: string;
  media_title?: string;
  media_singer?: string;
  lastUsedAt: string;
}

export interface ImportedIntegrationConfig {
  reportEndpoint?: string;
  token?: string;
  tokenName?: string;
  deviceName?: string;
  raw: Record<string, unknown>;
}

export interface AppStatePayload {
  config: ClientConfig;
  recentPresets: RecentPreset[];
  onboardingDismissed: boolean;
  locale?: string;
  reporterConfigPromptHandled?: boolean;
  verifiedGeneratedHashKey?: string;
}

export type ReporterLogLevel = "info" | "success" | "warn" | "error";

export interface ReporterLogEntry {
  id: string;
  timestamp: string;
  level: ReporterLogLevel;
  title: string;
  detail: string;
  titleKey?: string | null;
  titleParams?: Record<string, unknown> | null;
  detailKey?: string | null;
  detailParams?: Record<string, unknown> | null;
  payload?: Record<string, unknown> | null;
}

export interface RealtimeReporterSnapshot {
  running: boolean;
  logs: ReporterLogEntry[];
  currentActivity?: ActivityFeedItem | null;
  lastHeartbeatAt?: string | null;
  lastError?: string | null;
  lastPendingApprovalMessage?: string | null;
  lastPendingApprovalUrl?: string | null;
  /** Android: errors of plugins running in the background process, by plugin id. */
  pluginErrors?: Record<string, string>;
}

export interface AndroidPermissionStatus {
  usageAccessGranted: boolean;
  notificationListenerGranted: boolean;
  ignoringBatteryOptimizations?: boolean | null;
  error?: string | null;
}

export interface LocalizedTextEntry {
  text: string;
  key?: string | null;
  params?: Record<string, unknown> | null;
}

export interface PlatformProbeResult {
  success: boolean;
  summary: string;
  detail: string;
  guidance?: string[];
  summaryKey?: string | null;
  summaryParams?: Record<string, unknown> | null;
  detailKey?: string | null;
  detailParams?: Record<string, unknown> | null;
  guidanceEntries?: LocalizedTextEntry[] | null;
}

export interface PlatformSelfTestResult {
  platform: string;
  foreground: PlatformProbeResult;
  windowTitle: PlatformProbeResult;
  media: PlatformProbeResult;
}

export interface ExistingReporterConfig {
  found: boolean;
  path?: string;
  config?: ClientConfig;
}

export interface MobileConnectivityState {
  checking: boolean;
  checked: boolean;
  ok: boolean | null;
  summary: string;
  detail: string;
  checkedAt?: string | null;
}

/** A plain string, or one text per locale. */
export type PluginText = string | Record<string, string>;

export type PluginHook =
  | "provide"
  | "transform"
  | "metadata"
  | "before_action"
  | "action_middle"
  | "after_action"
  | "on_message";

export type PluginPermission =
  | "network"
  | "filesystem"
  | "local_ipc"
  | "broadcast"
  | "ui_script"
  | "report_access"
  | "ui_style"
  | "activity_control";

export interface PluginSettingSpec {
  key: string;
  type: "text" | "number" | "toggle" | "select";
  label: Record<string, string>;
  help?: Record<string, string>;
  default: unknown;
  options?: { value: string; label: Record<string, string> }[];
}

export interface PluginPathMount {
  /** As written in plugin.yaml. */
  host: string;
  /** Where it points on this machine; null when it is not mounted. */
  expanded: string | null;
  guest: string;
}

export interface PluginBroadcastSpec {
  action: string;
  requestAction?: string | null;
  requestPackage?: string | null;
  keyExtra?: string | null;
}

export interface PluginInfo {
  id: string;
  name: PluginText;
  version: string;
  forceRewrite: boolean;
  siteCss: boolean;
  description: PluginText | null;
  hooks: PluginHook[];
  permissions: PluginPermission[];
  allowedHosts: string[];
  allowedPaths: PluginPathMount[];
  ipc: string[];
  broadcasts: PluginBroadcastSpec[];
  settings: PluginSettingSpec[];
  values: Record<string, unknown>;
  ui: { style?: string; script?: string } | null;
  enabled: boolean;
  /** Approved before, but the manifest now asks for different permissions. */
  permissionsChanged: boolean;
  error: string | null;
}
