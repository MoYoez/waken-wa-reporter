<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";

import ConnectionPanel from "@/features/settings/components/ConnectionPanel.vue";
import SettingsAboutCard from "@/features/settings/components/SettingsAboutCard.vue";
import SettingsAiAgentCard from "@/features/settings/components/SettingsAiAgentCard.vue";
import SettingsAndroidNotificationCard from "@/features/settings/components/SettingsAndroidNotificationCard.vue";
import SettingsDiscordCard from "@/features/settings/components/SettingsDiscordCard.vue";
import SettingsPluginsCard from "@/features/settings/components/SettingsPluginsCard.vue";
import SettingsGeneralCard from "@/features/settings/components/SettingsGeneralCard.vue";
import SettingsReporterCard from "@/features/settings/components/SettingsReporterCard.vue";
import { useSettingsWorkspace } from "@/features/settings/composables/useSettingsWorkspace";
import { readDevicePlatform } from "@/lib/deviceInfo";
import type { SupportedLocale } from "@/i18n";
import type {
  ClientCapabilities,
  ClientConfig,
  DiscordPresenceSnapshot,
} from "@/types";

const props = defineProps<{
  modelValue: ClientConfig;
  locale: SupportedLocale;
  capabilities: ClientCapabilities;
  discordPresenceSnapshot: DiscordPresenceSnapshot;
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
  androidNotificationPermissionLoading,
  androidReporterNotificationPermissionGranted,
  autostartSupported,
  discordSupported,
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

const isAndroid = ref(false);

// Check device platform on initialization
readDevicePlatform().then((platform) => {
  isAndroid.value = platform === "android";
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

// Trigger the initial Android-only permission refresh as soon as the platform
// detection promise resolves. Using onMounted alone races against the async
// readDevicePlatform() IPC and would skip the initial refresh.
watch(
  isAndroid,
  (value) => {
    if (value) {
      void refreshAndroidReporterNotificationPermission({ silent: true });
    }
  },
  { immediate: true },
);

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

    <ConnectionPanel
      :model-value="modelValue"
      :capabilities="capabilities"
      :verified-generated-hash-key="verifiedGeneratedHashKey"
      @update:model-value="emit('update:modelValue', $event)"
      @imported="emit('imported', $event)"
    />

    <SettingsReporterCard
      v-if="reporterSupported"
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

    <SettingsAndroidNotificationCard
      v-if="isAndroid"
      :enabled="modelValue.androidReporterNotificationEnabled"
      :permission-granted="androidReporterNotificationPermissionGranted"
      :permission-loading="androidNotificationPermissionLoading"
      @update-enabled="updateField('androidReporterNotificationEnabled', $event)"
      @request-permission="handleRequestAndroidReporterNotificationPermission"
    />

    <SettingsGeneralCard
      :locale="props.locale"
      :locale-restart-required="localeRestartRequired"
      :restarting="restarting"
      :autostart-supported="autostartSupported"
      :launch-on-startup="modelValue.launchOnStartup"
      @update-locale="emit('update:locale', $event)"
      @update-launch-on-startup="updateField('launchOnStartup', $event)"
      @restart-app="emit('restartApp')"
    />

    <section v-if="reporterSupported || discordSupported" class="panel">
      <div class="panel-heading">
        <h3>{{ t("settings.extensions.title") }}</h3>
      </div>
      <div class="setting-list">
        <SettingsAiAgentCard
          v-if="reporterSupported"
          :model-value="modelValue.aiAgentBridge"
          :client-config="modelValue"
          @update:model-value="updateField('aiAgentBridge', $event)"
        />
        <SettingsDiscordCard
          v-if="discordSupported"
          :application-id="modelValue.discordApplicationId"
          :enabled="modelValue.discordEnabled"
          :last-error="discordPresenceSnapshot.lastError"
          @update-application-id="updateField('discordApplicationId', $event)"
          @update-enabled="updateField('discordEnabled', $event)"
        />
        <SettingsPluginsCard
          v-if="autostartSupported"
          :enabled="modelValue.pluginsEnabled"
          @update-enabled="updateField('pluginsEnabled', $event)"
        />
      </div>
    </section>

    <SettingsAboutCard :updater-supported="capabilities.updater" />
  </div>
</template>
