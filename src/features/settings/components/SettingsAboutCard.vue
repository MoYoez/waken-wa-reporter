<script setup lang="ts">
import { onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import Button from "primevue/button";
import { ArrowUpRight, Info } from "@lucide/vue";

import { getVersion } from "@tauri-apps/api/app";
import { openUrl } from "@tauri-apps/plugin-opener";
import { check } from "@tauri-apps/plugin-updater";

import { restartApp } from "@/lib/api";

defineProps<{
  updaterSupported: boolean;
}>();

const { t } = useI18n();

const version = ref("");
const checking = ref(false);
const checkResult = ref<
  | { kind: "idle" }
  | { kind: "uptodate" }
  | { kind: "available"; nextVersion: string }
  | { kind: "installing"; nextVersion: string }
  | { kind: "error"; message: string }
>({ kind: "idle" });

const CLIENT_REPO = "https://github.com/Waken-Wa/waken-wa-reporter";
const SERVER_REPO = "https://github.com/MoYoez/Waken-Wa";

onMounted(async () => {
  try {
    version.value = await getVersion();
  } catch {
    version.value = "";
  }
});

async function openExternal(url: string) {
  try {
    await openUrl(url);
  } catch {
    window.open(url, "_blank", "noopener,noreferrer");
  }
}

async function handleCheckForUpdate() {
  if (checking.value) return;
  checking.value = true;
  checkResult.value = { kind: "idle" };
  try {
    const update = await check();
    if (!update) {
      checkResult.value = { kind: "uptodate" };
      return;
    }
    checkResult.value = { kind: "installing", nextVersion: update.version };
    await update.downloadAndInstall();
    await restartApp();
  } catch (error) {
    checkResult.value = {
      kind: "error",
      message: error instanceof Error ? error.message : String(error),
    };
  } finally {
    checking.value = false;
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
          <small v-else-if="checkResult.kind === 'installing'">
            {{ t("settings.about.installing", { version: checkResult.nextVersion }) }}
          </small>
          <small v-else-if="checkResult.kind === 'error'" class="field-help-error">{{ checkResult.message }}</small>
        </div>
        <Button
          v-if="updaterSupported"
          :label="t('settings.about.checkUpdate')"
          severity="secondary"
          size="small"
          :loading="checking"
          @click="handleCheckForUpdate"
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
