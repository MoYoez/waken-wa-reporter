<script setup lang="ts">
import { onBeforeUnmount, onMounted, watch } from "vue";
import { useI18n } from "vue-i18n";

import ConnectionPanel from "@/features/settings/components/ConnectionPanel.vue";
import SettingsAboutCard from "@/features/settings/components/SettingsAboutCard.vue";
import SettingsAndroidNotificationCard from "@/features/settings/components/SettingsAndroidNotificationCard.vue";
import SettingsGeneralCard from "@/features/settings/components/SettingsGeneralCard.vue";
import SettingsReporterCard from "@/features/settings/components/SettingsReporterCard.vue";
import { useSettingsWorkspace } from "@/features/settings/composables/useSettingsWorkspace";
import { closeDevtools, openDevtools } from "@/lib/api";
import type { SupportedLocale } from "@/i18n";
import type {
  ClientCapabilities,
  ClientConfig,
} from "@/types";

const props = defineProps<{
  modelValue: ClientConfig;
  locale: SupportedLocale;
  capabilities: ClientCapabilities;
  verifiedGeneratedHashKey: string;
  localeRestartRequired: boolean;
  restarting: boolean;
}>();

const emit = defineEmits<{
  "update:modelValue": [value: ClientConfig];
  "update:locale": [value: SupportedLocale];
  imported: [message: string];
  restartApp: [];
}>();

const { t } = useI18n();

const {
  accessibilityPermissionLoading,
  isAndroid,
  androidPermissionStatus,
  handleOpenAndroidBatterySettings,
  androidNotificationPermissionLoading,
  androidReporterNotificationPermissionGranted,
  autostartSupported,
  handleRequestAndroidReporterNotificationPermission,
  handleRequestPermission,
  handleSelfTest,
  refreshAndroidReporterNotificationPermission,
  refreshAndroidPermissionStatus,
  reporterSupported,
  selfTestCards,
  selfTestLoading,
  selfTestPlatformHintKey,
  selfTestSupported,
  updateField,
  updateFields,
} = useSettingsWorkspace(props, {
  onUpdateModelValue: (value) => emit("update:modelValue", value),
});

let permissionRefreshTimer: number | undefined;

function refreshPermissionStateAfterReturn() {
  window.clearTimeout(permissionRefreshTimer);
  permissionRefreshTimer = window.setTimeout(() => {
    void refreshAndroidReporterNotificationPermission({ silent: true });
    void refreshAndroidPermissionStatus({ silent: true });
    void handleSelfTest({ silent: true });
  }, 250);
}

function handleVisibilityChange() {
  if (document.visibilityState === "visible" && isAndroid.value) {
    refreshPermissionStateAfterReturn();
  }
}

function handleWindowFocus() {
  if (isAndroid.value) {
    refreshPermissionStateAfterReturn();
  }
}

onMounted(() => {
  document.addEventListener("visibilitychange", handleVisibilityChange);
  window.addEventListener("focus", handleWindowFocus);
});

watch(
  isAndroid,
  (value) => {
    if (value) {
      void refreshAndroidPermissionStatus({ silent: true });
      void refreshAndroidReporterNotificationPermission({ silent: true });
    }
  },
  { immediate: true },
);

function handleUpdateDevtoolsEnabled(value: boolean) {
  updateField("devtoolsEnabled", value);
  if (!value) {
    void closeDevtools();
  }
}

function handleOpenDevtools() {
  void openDevtools();
}

onBeforeUnmount(() => {
  window.clearTimeout(permissionRefreshTimer);
  document.removeEventListener("visibilitychange", handleVisibilityChange);
  window.removeEventListener("focus", handleWindowFocus);
});
</script>

<template>
  <div class="workspace-grid">
    <header class="page-header">
      <h2>{{ t("app.sections.settings.title") }}</h2>
    </header>

    <div class="card-zone card-zone--settings">
      <div class="card-flex-row card-flex-row--primary">
        <ConnectionPanel
          class="card-slot card-slot--wide"
          :model-value="modelValue"
          :capabilities="capabilities"
          :verified-generated-hash-key="verifiedGeneratedHashKey"
          @update:model-value="emit('update:modelValue', $event)"
          @imported="emit('imported', $event)"
        />

        <SettingsReporterCard
          v-if="reporterSupported"
          class="card-slot card-slot--wide"
          :model-value="modelValue"
          :netease-media-source-supported="capabilities.neteaseNativeSmtc"
          :self-test-supported="selfTestSupported"
          :self-test-loading="selfTestLoading"
          :accessibility-permission-loading="accessibilityPermissionLoading"
          :self-test-cards="selfTestCards"
          :self-test-hint-key="selfTestPlatformHintKey"
          @update-fields="updateFields"
          @self-test="handleSelfTest"
          @request-permission="handleRequestPermission"
        />
      </div>

      <div class="card-flex-row card-flex-row--secondary">
        <SettingsGeneralCard
          class="card-slot card-slot--compact"
          :locale="props.locale"
          :locale-restart-required="localeRestartRequired"
          :restarting="restarting"
          :autostart-supported="autostartSupported"
          :launch-on-startup="modelValue.launchOnStartup"
          :devtools-supported="capabilities.devtools"
          :devtools-enabled="modelValue.devtoolsEnabled"
          @update-locale="emit('update:locale', $event)"
          @update-launch-on-startup="updateField('launchOnStartup', $event)"
          @update-devtools-enabled="handleUpdateDevtoolsEnabled"
          @open-devtools="handleOpenDevtools"
          @restart-app="emit('restartApp')"
        />

        <SettingsAndroidNotificationCard
          v-if="isAndroid"
          class="card-slot card-slot--compact"
          :enabled="modelValue.androidReporterNotificationEnabled"
          :permission-granted="androidReporterNotificationPermissionGranted"
          :permission-loading="androidNotificationPermissionLoading"
          :ignoring-battery-optimizations="androidPermissionStatus?.ignoringBatteryOptimizations"
          @open-battery-settings="handleOpenAndroidBatterySettings"
          @update-enabled="updateField('androidReporterNotificationEnabled', $event)"
          @request-permission="handleRequestAndroidReporterNotificationPermission"
        />

        <SettingsAboutCard
          class="card-slot card-slot--compact"
          :updater-supported="capabilities.updater"
          :update-channel="modelValue.updateChannel"
          @update-channel="updateField('updateChannel', $event)"
        />
      </div>
    </div>
  </div>
</template>
