<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import Button from "primevue/button";
import Select from "primevue/select";
import { ArrowUpRight, Info } from "@lucide/vue";

import { getVersion } from "@tauri-apps/api/app";
import { openUrl } from "@tauri-apps/plugin-opener";

import HelpTip from "@/app/components/HelpTip.vue";
import { checkAppUpdate, installAppUpdate, restartApp } from "@/lib/api";
import type { UpdateChannel } from "@/types";

const props = defineProps<{
  updaterSupported: boolean;
  updateChannel: UpdateChannel;
}>();

const emit = defineEmits<{
  updateChannel: [value: UpdateChannel];
}>();

const { t } = useI18n();

const version = ref("");
const busy = ref(false);
const checkResult = ref<
  | { kind: "idle" }
  | { kind: "uptodate" }
  | { kind: "available"; nextVersion: string }
  | { kind: "installing"; nextVersion: string }
  | { kind: "error"; message: string }
>({ kind: "idle" });

const channelOptions = computed(() => [
  { value: "stable" as const, label: t("settings.about.channels.stable") },
  { value: "nightly" as const, label: t("settings.about.channels.nightly") },
]);

const CLIENT_REPO = "https://github.com/Waken-Wa/waken-wa-reporter";
const SERVER_REPO = "https://github.com/MoYoez/Waken-Wa";

onMounted(async () => {
  try {
    version.value = await getVersion();
  } catch {
    version.value = "";
  }
});

watch(
  () => props.updateChannel,
  () => {
    if (!busy.value) {
      checkResult.value = { kind: "idle" };
    }
  },
);

async function openExternal(url: string) {
  try {
    await openUrl(url);
  } catch {
    window.open(url, "_blank", "noopener,noreferrer");
  }
}

async function handleCheckForUpdate() {
  busy.value = true;
  checkResult.value = { kind: "idle" };
  try {
    const result = await checkAppUpdate(props.updateChannel);
    if (!result.success) {
      throw new Error(result.error?.message || t("app.notify.updateFailedDetail"));
    }
    const update = result.data;
    if (!update?.available || !update.version) {
      checkResult.value = { kind: "uptodate" };
      return;
    }
    checkResult.value = { kind: "available", nextVersion: update.version };
  } catch (error) {
    checkResult.value = {
      kind: "error",
      message: error instanceof Error ? error.message : String(error),
    };
  } finally {
    busy.value = false;
  }
}

async function handleInstallUpdate(nextVersion: string) {
  busy.value = true;
  checkResult.value = { kind: "installing", nextVersion };
  try {
    const result = await installAppUpdate(props.updateChannel);
    if (!result.success) {
      throw new Error(result.error?.message || t("app.notify.updateFailedDetail"));
    }
    await restartApp();
  } catch (error) {
    checkResult.value = {
      kind: "error",
      message: error instanceof Error ? error.message : String(error),
    };
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <section class="ui-section panel">
    <div class="panel-heading">
      <div class="card-title-group">
        <span class="card-icon"><Info :size="16" /></span>
        <h3>{{ t("settings.about.title") }}</h3>
      </div>
    </div>
    <div class="surface-group setting-list">
      <div class="setting-row">
        <div class="setting-copy">
          <span>{{ t("settings.about.version") }}</span>
          <small class="setting-value--mono">{{ version || "-" }}</small>
          <small v-if="checkResult.kind === 'uptodate'">{{ t("settings.about.upToDate") }}</small>
          <small v-else-if="checkResult.kind === 'available'">
            {{ t("settings.about.available", { version: checkResult.nextVersion }) }}
          </small>
          <small v-else-if="checkResult.kind === 'installing'">
            {{ t("settings.about.installing", { version: checkResult.nextVersion }) }}
          </small>
          <small v-else-if="checkResult.kind === 'error'" class="field-help-error">{{ checkResult.message }}</small>
        </div>
        <Button
          v-if="checkResult.kind === 'available'"
          :label="t('settings.about.installUpdate')"
          size="small"
          @click="handleInstallUpdate(checkResult.nextVersion)"
        />
        <Button
          v-else-if="updaterSupported"
          :label="t('settings.about.checkUpdate')"
          severity="secondary"
          size="small"
          :loading="busy"
          @click="handleCheckForUpdate"
        />
      </div>
      <div v-if="updaterSupported" class="setting-row setting-row--field">
        <div class="setting-copy">
          <div class="setting-name">
            <span>{{ t("settings.about.channel") }}</span>
            <HelpTip :text="t('settings.about.channelHelp')" />
          </div>
        </div>
        <Select
          :model-value="updateChannel"
          :options="channelOptions"
          :aria-label="t('settings.about.channel')"
          option-label="label"
          option-value="value"
          @update:model-value="(value) => value && emit('updateChannel', value)"
        />
      </div>
      <div class="setting-row">
        <div class="setting-copy"><span>{{ t("settings.about.client") }}</span></div>
        <button type="button" class="setting-link" @click="openExternal(CLIENT_REPO)">
          <span>Waken-Wa/waken-wa-reporter</span>
          <ArrowUpRight :size="14" aria-hidden="true" />
        </button>
      </div>
      <div class="setting-row">
        <div class="setting-copy"><span>{{ t("settings.about.server") }}</span></div>
        <button type="button" class="setting-link" @click="openExternal(SERVER_REPO)">
          <span>MoYoez/Waken-Wa</span>
          <ArrowUpRight :size="14" aria-hidden="true" />
        </button>
      </div>
    </div>
  </section>
</template>
