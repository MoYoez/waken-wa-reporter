<script setup lang="ts">
import { onBeforeUnmount, onMounted, reactive, ref } from "vue";
import Button from "primevue/button";
import Dialog from "primevue/dialog";
import InputNumber from "primevue/inputnumber";
import InputText from "primevue/inputtext";
import Select from "primevue/select";
import ToggleSwitch from "primevue/toggleswitch";
import { useToast } from "primevue/usetoast";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { ChevronRight, Download, FileUp, FolderOpen, Puzzle, ShieldAlert, ShieldCheck } from "@lucide/vue";
import { useI18n } from "vue-i18n";

import HelpTip from "@/app/components/HelpTip.vue";
import {
  downloadPlugin,
  inspectPlugin,
  installPlugin,
  listPlugins,
  openPluginsDir,
  setPluginEnabled,
  setPluginSettings,
  uninstallPlugin,
} from "@/lib/api";
import PluginSlot from "@/plugins/PluginSlot.vue";
import { localize, registry } from "@/plugins/runtime";
import type { ApiResult, PluginInfo, PluginPermission, PluginSettingSpec } from "@/types";

defineProps<{
  enabled: boolean;
}>();

const emit = defineEmits<{
  updateEnabled: [value: boolean];
}>();

const PLUGINS_CHANGED_EVENT = "plugins-changed";
/** Permissions that can move data off the device, touch files, or control the client. */
const SENSITIVE_PERMISSIONS: PluginPermission[] = [
  "network",
  "filesystem",
  "local_ipc",
  "ui_script",
  "report_access",
];

interface Review {
  info: PluginInfo;
  /** Present when the review is for a package that is not installed yet. */
  install?: { fileName: string; bytes: number[] };
}

const { t } = useI18n();
const toast = useToast();

const plugins = ref<PluginInfo[]>([]);
/** Values being edited in each plugin's settings form, keyed by plugin id. */
const drafts = reactive<Record<string, Record<string, unknown>>>({});
const busy = ref(false);
const url = ref("");
const fileInput = ref<HTMLInputElement | null>(null);
const review = ref<Review | null>(null);
let unlisten: UnlistenFn | null = null;

function isSensitive(permission: PluginPermission) {
  return SENSITIVE_PERMISSIONS.includes(permission);
}

function permissionLabels(plugin: PluginInfo) {
  return plugin.permissions
    .map((permission) => t(`settings.plugins.permissions.${permission}.label`))
    .join(t("settings.plugins.listSeparator"));
}

function optionsOf(spec: PluginSettingSpec) {
  return (spec.options ?? []).map((option) => ({ value: option.value, label: localize(option.label) }));
}

function show(list: PluginInfo[]) {
  plugins.value = list;
  for (const plugin of list) drafts[plugin.id] = { ...plugin.values };
}

function fail(result: ApiResult<unknown>) {
  toast.add({
    severity: "error",
    summary: t("settings.plugins.failed"),
    detail: result.error?.message,
    life: 5000,
  });
}

async function refresh() {
  const result = await listPlugins();
  if (result.success && result.data) {
    show(result.data);
  } else {
    fail(result);
  }
}

async function run(action: () => Promise<ApiResult<PluginInfo[]>>) {
  busy.value = true;
  const result = await action();
  busy.value = false;
  if (result.success && result.data) {
    show(result.data);
    return true;
  }
  fail(result);
  return false;
}

function saveSetting(plugin: PluginInfo, key: string, value: unknown) {
  const values = { ...drafts[plugin.id], [key]: value };
  void run(() => setPluginSettings(plugin.id, values));
}

// Every install goes through the review dialog, so the user sees the
// permissions before anything is written to disk.
async function reviewPackage(fileName: string, bytes: number[]) {
  busy.value = true;
  const result = await inspectPlugin(fileName, bytes);
  busy.value = false;
  if (result.success && result.data) {
    review.value = { info: result.data, install: { fileName, bytes } };
  } else {
    fail(result);
  }
}

async function pickFile(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (!file) return;
  await reviewPackage(file.name, Array.from(new Uint8Array(await file.arrayBuffer())));
}

async function downloadFromUrl() {
  const address = url.value.trim();
  busy.value = true;
  const result = await downloadPlugin(address);
  busy.value = false;
  if (!result.success || !result.data) {
    fail(result);
    return;
  }
  await reviewPackage(new URL(address).pathname.split("/").pop() ?? "", result.data);
}

function toggle(plugin: PluginInfo, enabled: boolean) {
  if (enabled) {
    review.value = { info: plugin };
    return;
  }
  void run(() => setPluginEnabled(plugin.id, false));
}

async function approve() {
  const current = review.value!;
  review.value = null;
  if (current.install) {
    const { fileName, bytes } = current.install;
    if (await run(() => installPlugin(fileName, bytes))) url.value = "";
  } else {
    await run(() => setPluginEnabled(current.info.id, true));
  }
}

onMounted(async () => {
  await refresh();
  unlisten = await listen(PLUGINS_CHANGED_EVENT, () => void refresh());
});

onBeforeUnmount(() => unlisten?.());
</script>

<template>
  <div class="setting-row">
    <div class="setting-copy">
      <div class="setting-name">
        <label for="settings-plugins-enabled">{{ t("settings.plugins.title") }}</label>
        <HelpTip :text="t('settings.plugins.help')" />
      </div>
    </div>
    <ToggleSwitch
      :model-value="enabled"
      input-id="settings-plugins-enabled"
      @update:model-value="emit('updateEnabled', Boolean($event))"
    />
  </div>

  <div v-if="enabled" class="plugin-settings-list">
    <template v-for="plugin in plugins" :key="plugin.id">
      <article class="plugin-card">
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
              <small v-if="registry.errors[plugin.id]" class="field-help-error">{{ registry.errors[plugin.id] }}</small>
            </div>
          </div>
          <div class="plugin-actions">
          <Button
            :label="t('settings.plugins.uninstall')"
            severity="secondary"
            text
            size="small"
            :disabled="busy"
            @click="run(() => uninstallPlugin(plugin.id))"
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

      <details v-if="plugin.enabled && (plugin.settings.length || plugin.ui?.script)" class="disclosure plugin-settings">
        <summary>
          <ChevronRight :size="14" class="disclosure-icon" />{{ t("settings.plugins.settings") }}
        </summary>
        <div class="disclosure-body setting-list">
          <div
            v-for="spec in plugin.settings"
            :key="spec.key"
            class="setting-row"
            :class="{ 'setting-row--field': spec.type === 'text' || spec.type === 'select' }"
          >
            <div class="setting-copy">
              <div class="setting-name">
                <label :for="`plugin-${plugin.id}-${spec.key}`">{{ localize(spec.label) }}</label>
                <HelpTip v-if="spec.help" :text="localize(spec.help)" />
              </div>
            </div>
            <ToggleSwitch
              v-if="spec.type === 'toggle'"
              :model-value="Boolean(drafts[plugin.id][spec.key])"
              :input-id="`plugin-${plugin.id}-${spec.key}`"
              :disabled="busy"
              @update:model-value="saveSetting(plugin, spec.key, Boolean($event))"
            />
            <Select
              v-else-if="spec.type === 'select'"
              :model-value="drafts[plugin.id][spec.key]"
              :options="optionsOf(spec)"
              option-label="label"
              option-value="value"
              :input-id="`plugin-${plugin.id}-${spec.key}`"
              :disabled="busy"
              @update:model-value="saveSetting(plugin, spec.key, $event)"
            />
            <InputNumber
              v-else-if="spec.type === 'number'"
              v-model="drafts[plugin.id][spec.key] as number"
              class="setting-number"
              :use-grouping="false"
              :input-id="`plugin-${plugin.id}-${spec.key}`"
              :disabled="busy"
              @blur="saveSetting(plugin, spec.key, drafts[plugin.id][spec.key])"
            />
            <InputText
              v-else
              v-model="drafts[plugin.id][spec.key] as string"
              :id="`plugin-${plugin.id}-${spec.key}`"
              :disabled="busy"
              @change="saveSetting(plugin, spec.key, drafts[plugin.id][spec.key])"
            />
          </div>
          <PluginSlot name="plugin-settings" :plugin-id="plugin.id" />
        </div>
        </details>
      </article>
    </template>

    <section class="plugin-install-card">
      <div class="plugin-install-copy">
        <span class="plugin-install-icon"><Puzzle :size="18" /></span>
        <div>
          <strong>{{ t("settings.plugins.install") }}</strong>
          <small>{{ t("settings.plugins.urlPlaceholder") }}</small>
        </div>
      </div>
      <div class="setting-control plugin-install">
        <InputText
          v-model="url"
          :placeholder="t('settings.plugins.urlPlaceholder')"
          :aria-label="t('settings.plugins.urlPlaceholder')"
        />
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
          v-tooltip.top="t('settings.plugins.openDir')"
          :aria-label="t('settings.plugins.openDir')"
          severity="secondary"
          size="small"
          @click="run(openPluginsDir)"
        >
          <template #icon><FolderOpen :size="15" /></template>
        </Button>
        <input ref="fileInput" type="file" accept=".zip,.wasm" class="sr-only" @change="pickFile" />
      </div>
    </section>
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
          <strong class="plugin-review-title">
            {{ review.install ? t("settings.plugins.reviewInstall") : t("settings.plugins.reviewEnable") }}
          </strong>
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
            </li>
          </ul>
        </div>
      </div>
    </template>
    <template #footer>
      <Button :label="t('settings.plugins.cancel')" severity="secondary" text @click="review = null" />
      <Button
        :label="review?.install ? t('settings.plugins.approveInstall') : t('settings.plugins.approveEnable')"
        :severity="review?.info.permissions.some(isSensitive) ? 'danger' : undefined"
        @click="approve"
      />
    </template>
  </Dialog>
</template>
