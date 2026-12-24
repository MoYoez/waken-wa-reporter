<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, reactive, ref, watch } from "vue";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import Button from "primevue/button";
import Dialog from "primevue/dialog";
import InputText from "primevue/inputtext";
import ToggleSwitch from "primevue/toggleswitch";
import { useToast } from "primevue/usetoast";
import {
  Download,
  FileUp,
  FolderOpen,
  Puzzle,
  ShieldAlert,
  ShieldCheck,
  SlidersHorizontal,
  Upload,
} from "@lucide/vue";
import { useI18n } from "vue-i18n";

import HelpTip from "@/app/components/HelpTip.vue";
import PluginSettingsDetail from "@/features/plugins/components/PluginSettingsDetail.vue";
import {
  downloadPlugin,
  inspectPlugin,
  installPlugin,
  openPluginsDir,
  readDroppedPluginFile,
  setPluginEnabled,
  setPluginSettings,
  uninstallPlugin,
} from "@/lib/api";
import { localize, registry } from "@/plugins/runtime";
import {
  installedPlugins,
  isPluginConfigurable,
  refreshInstalledPlugins,
  setInstalledPlugins,
} from "@/plugins/store";
import type { ApiResult, PluginInfo, PluginPermission } from "@/types";

const props = defineProps<{
  enabled: boolean;
  /** Desktop: the plugin folder can be opened, and packages can be dropped here. */
  folderAccess: boolean;
  /** Errors reported by the background process, by plugin id. */
  backgroundErrors: Record<string, string>;
  activePluginId: string | null;
}>();

const emit = defineEmits<{
  updateEnabled: [value: boolean];
  selectPlugin: [pluginId: string | null];
}>();

/** Permissions that can move data off the device, touch files, or control the client. */
const SENSITIVE_PERMISSIONS: PluginPermission[] = [
  "network",
  "filesystem",
  "local_ipc",
  "broadcast",
  "ui_script",
  "report_access",
];

interface Review {
  info: PluginInfo;
  /** Present when the review is for a package that is not installed yet. */
  install?: { fileName: string; bytes: number[]; fromUrl?: boolean };
}

interface PendingPackage {
  fileName: string;
  bytes: number[];
  fromUrl?: boolean;
}

const { t } = useI18n();
const toast = useToast();

const drafts = reactive<Record<string, Record<string, unknown>>>({});
const busy = ref(false);
const dragging = ref(false);
const htmlDragDepth = ref(0);
const url = ref("");
const fileInput = ref<HTMLInputElement | null>(null);
const reviewQueue = ref<Review[]>([]);
const batchTotal = ref(0);
const batchPosition = ref(0);
const batchInstalledCount = ref(0);
let unlistenDragDrop: (() => void) | null = null;

const review = computed(() => reviewQueue.value[0] ?? null);
const isBatchReview = computed(() => batchTotal.value > 1);

const activePlugin = computed(() =>
  props.activePluginId
    ? installedPlugins.value.find((plugin) => plugin.id === props.activePluginId) ?? null
    : null,
);

function syncDrafts(list: PluginInfo[]) {
  for (const plugin of list) {
    drafts[plugin.id] = { ...plugin.values };
  }
}

watch(installedPlugins, syncDrafts, { immediate: true });

function isSensitive(permission: PluginPermission) {
  return SENSITIVE_PERMISSIONS.includes(permission);
}

function isSupportedPackageName(name: string) {
  const lower = name.trim().toLowerCase();
  return lower.endsWith(".zip") || lower.endsWith(".wasm");
}

function baseFileName(filePath: string) {
  const segments = filePath.split(/[/\\]/);
  return segments[segments.length - 1] || filePath;
}

function permissionLabels(plugin: PluginInfo) {
  return plugin.permissions
    .map((permission) => t(`settings.plugins.permissions.${permission}.label`))
    .join(t("settings.plugins.listSeparator"));
}

function fail(result: ApiResult<unknown>) {
  toast.add({
    severity: "error",
    summary: t("settings.plugins.failed"),
    detail: result.error?.message,
    life: 5000,
  });
}

function failMessage(detail: string) {
  toast.add({
    severity: "error",
    summary: t("settings.plugins.failed"),
    detail,
    life: 5000,
  });
}

function notifyUnsupportedFiles(names: string[]) {
  if (!names.length) return;
  toast.add({
    severity: "warn",
    summary: t("settings.plugins.failed"),
    detail: t("settings.plugins.unsupportedFiles", { files: names.join(", ") }),
    life: 5000,
  });
}

async function run(action: () => Promise<ApiResult<PluginInfo[]>>) {
  busy.value = true;
  const result = await action();
  busy.value = false;
  if (result.success && result.data) {
    setInstalledPlugins(result.data);
    return true;
  }
  fail(result);
  return false;
}

function saveSetting(plugin: PluginInfo, key: string, value: unknown) {
  const values = { ...drafts[plugin.id], [key]: value };
  void run(() => setPluginSettings(plugin.id, values));
}

function resetBatchProgress() {
  reviewQueue.value = [];
  batchTotal.value = 0;
  batchPosition.value = 0;
  batchInstalledCount.value = 0;
}

function enqueueReviews(items: Review[]) {
  if (!items.length) return;
  if (reviewQueue.value.length === 0) {
    reviewQueue.value = items;
    batchTotal.value = items.length;
    batchPosition.value = 1;
    batchInstalledCount.value = 0;
  } else {
    reviewQueue.value = [...reviewQueue.value, ...items];
    batchTotal.value += items.length;
  }
}

async function reviewPackages(packages: PendingPackage[]) {
  if (!packages.length) return;
  busy.value = true;
  const inspected: Review[] = [];
  try {
    for (const pkg of packages) {
      const result = await inspectPlugin(pkg.fileName, pkg.bytes);
      if (result.success && result.data) {
        inspected.push({
          info: result.data,
          install: { fileName: pkg.fileName, bytes: pkg.bytes, fromUrl: pkg.fromUrl },
        });
      } else {
        failMessage(`${pkg.fileName}: ${result.error?.message || t("settings.plugins.failed")}`);
      }
    }
  } finally {
    busy.value = false;
  }
  enqueueReviews(inspected);
}

async function handleSelectedFiles(fileList: File[]) {
  if (!fileList.length) return;
  if (!props.enabled) {
    toast.add({
      severity: "info",
      summary: t("settings.plugins.title"),
      detail: t("settings.plugins.dropDisabledHint"),
      life: 4000,
    });
    return;
  }
  const unsupported: string[] = [];
  const packages: PendingPackage[] = [];
  for (const file of fileList) {
    if (!isSupportedPackageName(file.name)) {
      unsupported.push(file.name);
      continue;
    }
    packages.push({
      fileName: file.name,
      bytes: Array.from(new Uint8Array(await file.arrayBuffer())),
    });
  }
  notifyUnsupportedFiles(unsupported);
  await reviewPackages(packages);
}

async function handleDroppedPaths(paths: string[]) {
  if (!paths.length) return;
  if (!props.enabled) {
    toast.add({
      severity: "info",
      summary: t("settings.plugins.title"),
      detail: t("settings.plugins.dropDisabledHint"),
      life: 4000,
    });
    return;
  }
  const unsupported: string[] = [];
  const packages: PendingPackage[] = [];
  busy.value = true;
  try {
    for (const filePath of paths) {
      const name = baseFileName(filePath);
      if (!isSupportedPackageName(name)) {
        unsupported.push(name);
        continue;
      }
      const result = await readDroppedPluginFile(filePath);
      if (result.success && result.data) {
        packages.push({
          fileName: result.data.fileName,
          bytes: result.data.bytes,
        });
      } else {
        failMessage(`${name}: ${result.error?.message || t("settings.plugins.failed")}`);
      }
    }
  } finally {
    busy.value = false;
  }
  notifyUnsupportedFiles(unsupported);
  await reviewPackages(packages);
}

async function pickFiles(event: Event) {
  const input = event.target as HTMLInputElement;
  const files = input.files ? Array.from(input.files) : [];
  input.value = "";
  await handleSelectedFiles(files);
}

function handleDragEnter(event: DragEvent) {
  if (!event.dataTransfer?.types.includes("Files")) return;
  event.preventDefault();
  htmlDragDepth.value += 1;
  dragging.value = true;
}

function handleDragOver(event: DragEvent) {
  if (!event.dataTransfer?.types.includes("Files")) return;
  event.preventDefault();
  if (event.dataTransfer) {
    event.dataTransfer.dropEffect = "copy";
  }
  dragging.value = true;
}

function handleDragLeave(event: DragEvent) {
  if (!event.dataTransfer?.types.includes("Files")) return;
  event.preventDefault();
  htmlDragDepth.value = Math.max(0, htmlDragDepth.value - 1);
  if (htmlDragDepth.value === 0) {
    dragging.value = false;
  }
}

async function handleDrop(event: DragEvent) {
  event.preventDefault();
  htmlDragDepth.value = 0;
  dragging.value = false;
  const files = event.dataTransfer?.files ? Array.from(event.dataTransfer.files) : [];
  if (files.length) {
    await handleSelectedFiles(files);
  }
}

async function downloadFromUrl() {
  const address = url.value.trim();
  if (!address) return;
  busy.value = true;
  const result = await downloadPlugin(address);
  busy.value = false;
  if (!result.success || !result.data) {
    fail(result);
    return;
  }
  let fileName = "";
  try {
    fileName = new URL(address).pathname.split("/").pop() ?? "";
  } catch {
    fileName = address.split("/").pop() ?? "";
  }
  await reviewPackages([{ fileName, bytes: result.data, fromUrl: true }]);
}

function toggle(plugin: PluginInfo, enabled: boolean) {
  if (enabled) {
    enqueueReviews([{ info: plugin }]);
    return;
  }
  void run(() => setPluginEnabled(plugin.id, false));
}

function advanceQueue(installed: boolean) {
  if (installed) {
    batchInstalledCount.value += 1;
  }
  const remaining = reviewQueue.value.slice(1);
  if (remaining.length > 0) {
    reviewQueue.value = remaining;
    batchPosition.value += 1;
    return;
  }
  const totalInstalled = batchInstalledCount.value;
  const wasBatch = batchTotal.value > 1;
  resetBatchProgress();
  if (wasBatch && totalInstalled > 0) {
    toast.add({
      severity: "success",
      summary: t("settings.plugins.batchInstalledSummary"),
      detail: t("settings.plugins.batchInstalledDetail", { count: totalInstalled }),
      life: 3500,
    });
  }
}

async function approve() {
  const current = review.value;
  if (!current) return;
  let ok = false;
  if (current.install) {
    const { fileName, bytes, fromUrl } = current.install;
    ok = await run(() => installPlugin(fileName, bytes));
    if (ok && fromUrl) url.value = "";
  } else {
    ok = await run(() => setPluginEnabled(current.info.id, true));
  }
  advanceQueue(ok);
}

function skipCurrent() {
  advanceQueue(false);
}

function cancelReview() {
  const totalInstalled = batchInstalledCount.value;
  const wasBatch = batchTotal.value > 1;
  resetBatchProgress();
  if (wasBatch && totalInstalled > 0) {
    toast.add({
      severity: "success",
      summary: t("settings.plugins.batchInstalledSummary"),
      detail: t("settings.plugins.batchInstalledDetail", { count: totalInstalled }),
      life: 3500,
    });
  }
}

async function handleUninstall(plugin: PluginInfo) {
  const removed = await run(() => uninstallPlugin(plugin.id));
  if (removed && props.activePluginId === plugin.id) {
    emit("selectPlugin", null);
  }
}

onMounted(async () => {
  const result = await refreshInstalledPlugins();
  if (!result.success && result.error?.message) {
    // Ignore missing Tauri runtime in plain browser preview.
    if (!result.error.message.includes("invoke")) {
      fail(result);
    }
  }

  try {
    unlistenDragDrop = await getCurrentWebview().onDragDropEvent((event) => {
      if (event.payload.type === "enter" || event.payload.type === "over") {
        dragging.value = true;
      } else if (event.payload.type === "leave") {
        dragging.value = false;
      } else if (event.payload.type === "drop") {
        dragging.value = false;
        void handleDroppedPaths(event.payload.paths);
      }
    });
  } catch {
    // Ignore outside the Tauri desktop runtime; HTML5 drag-drop still works in browser preview.
  }
});

onBeforeUnmount(() => {
  unlistenDragDrop?.();
  unlistenDragDrop = null;
});
</script>

<template>
  <PluginSettingsDetail
    v-if="enabled && activePlugin && isPluginConfigurable(activePlugin)"
    :plugin="activePlugin"
    :draft="drafts[activePlugin.id] ?? {}"
    :busy="busy"
    @back="emit('selectPlugin', null)"
    @toggle="toggle(activePlugin, $event)"
    @uninstall="handleUninstall(activePlugin)"
    @save-setting="(key, value) => saveSetting(activePlugin!, key, value)"
  />

  <div
    v-else
    class="workspace-grid"
    :class="{ 'plugins-workspace--dragging': dragging }"
    @dragenter="handleDragEnter"
    @dragover="handleDragOver"
    @dragleave="handleDragLeave"
    @drop="handleDrop"
  >
    <header class="page-header">
      <h2>{{ t("app.sections.extensions.title") }}</h2>
      <div class="page-actions">
        <div class="header-toggle-pill">
          <div class="setting-name">
            <label for="extensions-plugins-enabled">{{ t("settings.plugins.title") }}</label>
            <HelpTip :text="t('settings.plugins.help')" />
          </div>
          <ToggleSwitch
            :model-value="enabled"
            input-id="extensions-plugins-enabled"
            @update:model-value="emit('updateEnabled', Boolean($event))"
          />
        </div>
        <Button
          v-if="folderAccess"
          v-tooltip.top="t('settings.plugins.openDir')"
          :aria-label="t('settings.plugins.openDir')"
          severity="secondary"
          size="small"
          @click="run(openPluginsDir)"
        >
          <template #icon><FolderOpen :size="15" /></template>
        </Button>
      </div>
    </header>

    <div v-if="!enabled" class="card-zone">
      <section class="ui-section panel">
        <div class="panel-heading">
          <div class="card-title-group">
            <span class="card-icon card-icon--accent"><Puzzle :size="16" /></span>
            <h3>{{ t("settings.plugins.title") }}</h3>
          </div>
        </div>
        <div class="surface-group">
          <p class="muted-copy">{{ t("settings.plugins.disabledHint") }}</p>
        </div>
      </section>
    </div>

    <div v-else class="card-zone">
      <section class="ui-section panel">
        <div class="panel-heading">
          <div class="card-title-group">
            <span class="card-icon card-icon--accent"><Puzzle :size="16" /></span>
            <h3>{{ t("settings.plugins.installed") }}</h3>
          </div>
          <small v-if="installedPlugins.length">{{ installedPlugins.length }}</small>
        </div>

        <div v-if="installedPlugins.length" class="plugin-card-deck">
          <article v-for="plugin in installedPlugins" :key="plugin.id" class="surface-group plugin-card">
            <div class="plugin-card-header">
              <div class="plugin-card-copy">
                <span class="plugin-card-icon"><Puzzle :size="18" /></span>
                <div class="setting-copy">
                  <div class="setting-name">
                    <label :for="`plugin-${plugin.id}`">{{ localize(plugin.name) }}</label>
                    <HelpTip v-if="plugin.description" :text="localize(plugin.description)" />
                  </div>
                  <div class="plugin-card-tags">
                    <small v-if="plugin.version" class="plugin-tag plugin-tag--version">v{{ plugin.version }}</small>
                    <small class="plugin-tag plugin-tag--id">{{ plugin.id }}</small>
                    <small v-if="plugin.forceRewrite" class="plugin-tag plugin-tag--accent">{{ t("settings.plugins.forceRewrite") }}</small>
                    <small v-if="plugin.siteCss" class="plugin-tag plugin-tag--permission">{{ t("settings.plugins.siteCss") }}</small>
                    <small v-if="plugin.permissions.length" class="plugin-tag plugin-tag--permission">{{ permissionLabels(plugin) }}</small>
                  </div>
                  <small v-if="plugin.permissionsChanged" class="field-help-error">
                    {{ t("settings.plugins.permissionsChanged") }}
                  </small>
                  <small v-if="plugin.error" class="field-help-error">{{ plugin.error }}</small>
                  <small
                    v-if="backgroundErrors[plugin.id] && backgroundErrors[plugin.id] !== plugin.error"
                    class="field-help-error"
                  >{{ backgroundErrors[plugin.id] }}</small>
                  <small v-if="registry.errors[plugin.id]" class="field-help-error">{{ registry.errors[plugin.id] }}</small>
                </div>
              </div>
              <div class="plugin-actions">
                <Button
                  v-if="isPluginConfigurable(plugin)"
                  :label="t('settings.plugins.configure')"
                  severity="secondary"
                  size="small"
                  :disabled="busy"
                  @click="emit('selectPlugin', plugin.id)"
                >
                  <template #icon><SlidersHorizontal :size="14" /></template>
                </Button>
                <Button
                  :label="t('settings.plugins.uninstall')"
                  severity="secondary"
                  text
                  size="small"
                  :disabled="busy"
                  @click="handleUninstall(plugin)"
                />
                <!-- Stays on while its review is open, and flips back if the review is cancelled. -->
                <ToggleSwitch
                  :model-value="plugin.enabled || review?.info.id === plugin.id"
                  :input-id="`plugin-${plugin.id}`"
                  :disabled="busy || !plugin.version"
                  @update:model-value="toggle(plugin, Boolean($event))"
                />
              </div>
            </div>
          </article>
        </div>
        <div v-else class="surface-group">
          <p class="muted-copy">{{ t(folderAccess ? "settings.plugins.emptyList" : "settings.plugins.emptyListNoDrop") }}</p>
        </div>
      </section>

      <section class="ui-section panel">
        <div class="panel-heading">
          <div class="card-title-group">
            <span class="card-icon"><Download :size="16" /></span>
            <h3>{{ t("settings.plugins.install") }}</h3>
          </div>
        </div>
        <div class="surface-group surface-group--stack">
          <div class="plugin-install-bar">
            <InputText
              v-model="url"
              :placeholder="t('settings.plugins.urlPlaceholder')"
              :aria-label="t('settings.plugins.urlPlaceholder')"
            />
            <div class="plugin-install-actions">
              <Button
                v-tooltip.top="t('settings.plugins.download')"
                :aria-label="t('settings.plugins.download')"
                severity="secondary"
                size="small"
                :disabled="busy || !url.trim()"
                @click="downloadFromUrl"
              >
                <template #icon><Download :size="15" /></template>
              </Button>
              <Button
                v-tooltip.top="t('settings.plugins.fromFile')"
                :aria-label="t('settings.plugins.fromFile')"
                severity="secondary"
                size="small"
                :disabled="busy"
                @click="fileInput?.click()"
              >
                <template #icon><FileUp :size="15" /></template>
              </Button>
              <Button
                v-if="folderAccess"
                v-tooltip.top="t('settings.plugins.openDir')"
                :aria-label="t('settings.plugins.openDir')"
                severity="secondary"
                size="small"
                @click="run(openPluginsDir)"
              >
                <template #icon><FolderOpen :size="15" /></template>
              </Button>
            </div>
            <input ref="fileInput" type="file" accept=".zip,.wasm" multiple class="sr-only" @change="pickFiles" />
          </div>

          <button
            v-if="folderAccess"
            type="button"
            class="plugin-dropzone"
            :class="{ 'plugin-dropzone--active': dragging }"
            :disabled="busy"
            @click="fileInput?.click()"
          >
            <span class="plugin-dropzone-icon"><Upload :size="18" /></span>
            <span class="plugin-dropzone-copy">
              <strong>{{ dragging ? t("settings.plugins.dropActive") : t("settings.plugins.dropTitle") }}</strong>
              <small>{{ t("settings.plugins.dropHint") }}</small>
            </span>
          </button>
        </div>
      </section>
    </div>
  </div>

  <Dialog
    :visible="review !== null"
    modal
    :closable="false"
    class="plugin-review"
  >
    <template #header>
      <div v-if="review" class="plugin-review-header">
        <span class="plugin-review-icon">
          <Puzzle :size="20" />
        </span>
        <div class="plugin-review-heading">
          <div class="plugin-review-title-row">
            <strong class="plugin-review-title">
              {{ review.install ? t("settings.plugins.reviewInstall") : t("settings.plugins.reviewEnable") }}
            </strong>
            <span v-if="isBatchReview" class="plugin-review-batch-badge">
              {{ t("settings.plugins.reviewBatchProgress", { current: batchPosition, total: batchTotal }) }}
            </span>
          </div>
          <span class="plugin-review-meta">
            <code>{{ review.info.id }}</code>
            <span>v{{ review.info.version }}</span>
          </span>
        </div>
      </div>
    </template>
    <template v-if="review">
      <div class="plugin-review-content">
        <div class="plugin-review-summary">
          <p class="plugin-review-name">
            <b>{{ localize(review.info.name) }}</b>
            <small>v{{ review.info.version }}</small>
          </p>
          <p v-if="review.info.description" class="plugin-review-description">{{ localize(review.info.description) }}</p>
        </div>

        <div class="plugin-review-warning" :data-safe="review.info.permissions.length ? undefined : ''">
          <ShieldCheck v-if="review.info.permissions.length === 0" :size="18" />
          <ShieldAlert v-else :size="18" />
          <div>
            <strong>{{ review.info.permissions.length ? t("settings.plugins.reviewWarning") : t("settings.plugins.noPermissions") }}</strong>
            <span v-if="review.info.permissions.length">
              {{ t("settings.plugins.permissionCount", { count: review.info.permissions.length }) }}
            </span>
          </div>
        </div>

        <div v-if="review.info.permissions.length" class="plugin-review-permission-section">
          <div class="plugin-review-permission-heading">
            <span>{{ t("settings.plugins.permissionTitle") }}</span>
            <span class="plugin-review-permission-count">{{ review.info.permissions.length }}</span>
          </div>
          <ul class="plugin-review-permissions">
            <li
              v-for="permission in review.info.permissions"
              :key="permission"
              :data-sensitive="isSensitive(permission) ? '' : undefined"
            >
              <b>{{ t(`settings.plugins.permissions.${permission}.label`) }}</b>
              <span>{{ t(`settings.plugins.permissions.${permission}.detail`) }}</span>
              <code v-if="permission === 'network'">{{ review.info.allowedHosts.join(", ") }}</code>
              <template v-if="permission === 'filesystem'">
                <code v-for="mount in review.info.allowedPaths" :key="mount.host">
                  {{ mount.host }} → {{ mount.expanded ?? t("settings.plugins.notMounted") }}
                </code>
              </template>
              <code v-if="permission === 'local_ipc'">{{ review.info.ipc.join(", ") }}</code>
              <template v-if="permission === 'broadcast'">
                <code v-for="spec in review.info.broadcasts" :key="spec.action">
                  {{ spec.action }}<template v-if="spec.requestAction && spec.requestPackage"> ({{ spec.requestAction }} → {{ spec.requestPackage }})</template>
                </code>
              </template>
            </li>
          </ul>
        </div>
      </div>
    </template>
    <template #footer>
      <Button
        :label="isBatchReview ? t('settings.plugins.cancelAll') : t('settings.plugins.cancel')"
        severity="secondary"
        text
        :disabled="busy"
        @click="cancelReview"
      />
      <Button
        v-if="reviewQueue.length > 1"
        :label="t('settings.plugins.skip')"
        severity="secondary"
        text
        :disabled="busy"
        @click="skipCurrent"
      />
      <Button
        :label="review?.install ? t('settings.plugins.approveInstall') : t('settings.plugins.approveEnable')"
        :severity="review?.info.permissions.some(isSensitive) ? 'danger' : undefined"
        :loading="busy"
        @click="approve"
      />
    </template>
  </Dialog>
</template>
