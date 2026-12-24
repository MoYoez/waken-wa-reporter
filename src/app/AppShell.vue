<script setup lang="ts">
import { computed, watch } from "vue";
import Toast from "primevue/toast";

import AppSidebar from "@/app/components/AppSidebar.vue";
import MobileTabbar from "@/app/components/MobileTabbar.vue";
import OnboardingDialog from "@/app/components/OnboardingDialog.vue";
import PendingApprovalDialog from "@/app/components/PendingApprovalDialog.vue";
import PendingSaveFloat from "@/app/components/PendingSaveFloat.vue";
import { useAppShell } from "@/app/composables/useAppShell";
import type { PluginNavItem } from "@/app/types";
import ActivityWorkspace from "@/features/activity/components/ActivityWorkspace.vue";
import InspirationWorkspace from "@/features/inspiration/components/InspirationWorkspace.vue";
import OverviewWorkspace from "@/features/overview/components/OverviewWorkspace.vue";
import PluginsWorkspace from "@/features/plugins/components/PluginsWorkspace.vue";
import RealtimeWorkspace from "@/features/realtime/components/RealtimeWorkspace.vue";
import SettingsWorkspace from "@/features/settings/components/SettingsWorkspace.vue";
import { localize, usePluginRuntime } from "@/plugins/runtime";
import { configurablePlugins, usePluginsSync } from "@/plugins/store";

const {
  activePluginId,
  activeSection,
  applyLocale,
  applySettingsChanges,
  capabilities,
  closeOnboarding,
  closePendingApprovalDialog,
  completeOnboardingSetup,
  config,
  currentLocale,
  existingReporterConfig,
  handlePendingApproval,
  handlePresetSaved,
  handleRestartApp,
  handleStartReporter,
  handleStopReporter,
  hasPendingSettingsChanges,
  importingReporterConfig,
  isNativeNotice,
  isPhone,
  localeRestartRequired,
  mobileConnectivity,
  notifyImport,
  onboardingDraftConfig,
  onboardingSetupMode,
  pendingApprovalDialogVisible,
  readiness,
  recentPresets,
  rememberVerifiedGeneratedHashKey,
  reporterBusy,
  reporterConfigPromptHandled,
  reporterSnapshot,
  reporterSupported,
  revertPendingSettings,
  runMobileConnectivityProbe,
  selectPlugin,
  selectSection,
  settingsRestarting,
  shouldShowOnboarding,
  skipExistingReporterConfig,
  startSetup,
  updateConfig,
  updateOnboardingDraftConfig,
  useExistingReporterConfig,
  verifiedGeneratedHashKey,
  visibleSections,
  persistedConfig,
} = useAppShell();

// Plugin UI follows the saved switch, like the plugin hooks in the backend.
usePluginRuntime(() => persistedConfig.value.pluginsEnabled);
usePluginsSync(() => capabilities.value.plugins);

const pluginTabs = computed<PluginNavItem[]>(() => {
  if (!capabilities.value.plugins || !config.value.pluginsEnabled) return [];
  return configurablePlugins.value.map((plugin) => ({
    id: plugin.id,
    title: localize(plugin.name) || plugin.id,
  }));
});

watch(
  [() => config.value.pluginsEnabled, pluginTabs],
  ([enabled, tabs]) => {
    if (!activePluginId.value) return;
    if (!enabled || !tabs.some((tab) => tab.id === activePluginId.value)) {
      selectPlugin(null);
    }
  },
);

function handleUpdatePluginsEnabled(value: boolean) {
  updateConfig({ ...config.value, pluginsEnabled: value });
}
</script>

<template>
  <div
    class="app-root"
    :class="{ 'has-pending-save': hasPendingSettingsChanges, 'phone-mode': isPhone }"
  >
    <Toast
      v-if="!isNativeNotice"
      :position="isPhone ? 'bottom-center' : 'top-right'"
    />

    <OnboardingDialog
      :visible="shouldShowOnboarding"
      :setup-mode="onboardingSetupMode"
      :reporter-supported="reporterSupported"
      :existing-reporter-config="existingReporterConfig"
      :reporter-config-prompt-handled="reporterConfigPromptHandled"
      :importing-reporter-config="importingReporterConfig"
      :model-value="onboardingDraftConfig"
      :capabilities="capabilities"
      :verified-generated-hash-key="verifiedGeneratedHashKey"
      @close="closeOnboarding"
      @start-setup="startSetup"
      @skip-existing-config="skipExistingReporterConfig"
      @use-existing-config="useExistingReporterConfig"
      @complete="completeOnboardingSetup"
      @back="onboardingSetupMode = false"
      @update:model-value="updateOnboardingDraftConfig"
      @imported="notifyImport"
    />

    <PendingApprovalDialog
      :visible="pendingApprovalDialogVisible"
      :message="reporterSnapshot.lastPendingApprovalMessage"
      :approval-url="reporterSnapshot.lastPendingApprovalUrl"
      @close="closePendingApprovalDialog"
    />

    <transition name="pending-save-float">
      <PendingSaveFloat
        v-if="hasPendingSettingsChanges"
        @apply="applySettingsChanges"
        @revert="revertPendingSettings"
      />
    </transition>

    <div class="app-shell" :class="{ 'phone-nav': isPhone }">
      <AppSidebar
        v-if="!isPhone"
        :visible-sections="visibleSections"
        :active-section="activeSection"
        :plugin-tabs="pluginTabs"
        :active-plugin-id="activePluginId"
        :readiness="readiness"
        :reporter-supported="reporterSupported"
        :reporter-running="reporterSnapshot.running"
        @select="selectSection"
        @select-plugin="selectPlugin"
      />

      <main class="app-main">
        <OverviewWorkspace
          v-if="activeSection === 'overview'"
          :config="config"
          :readiness="readiness"
          :capabilities="capabilities"
          :mobile-connectivity="mobileConnectivity"
          :reporter-snapshot="reporterSnapshot"
          :reporter-busy="reporterBusy"
          @start-reporter="handleStartReporter"
          @stop-reporter="handleStopReporter"
          @retry-mobile-connectivity="runMobileConnectivityProbe(true)"
          @open-logs="selectSection('realtime')"
        />

        <PluginsWorkspace
          v-else-if="activeSection === 'extensions'"
          :enabled="config.pluginsEnabled"
          :folder-access="capabilities.pluginFolder"
          :background-errors="reporterSnapshot.pluginErrors ?? {}"
          :active-plugin-id="activePluginId"
          @update-enabled="handleUpdatePluginsEnabled"
          @select-plugin="selectPlugin"
        />

        <SettingsWorkspace
          v-else-if="activeSection === 'settings'"
          :model-value="config"
          :capabilities="capabilities"
          :verified-generated-hash-key="verifiedGeneratedHashKey"
          :locale="currentLocale"
          :locale-restart-required="localeRestartRequired"
          :restarting="settingsRestarting"
          @update:model-value="updateConfig"
          @update:locale="applyLocale($event, true)"
          @restart-app="handleRestartApp"
          @imported="notifyImport"
        />

        <ActivityWorkspace
          v-else-if="activeSection === 'activity'"
          :config="config"
          :capabilities="capabilities"
          :recent-presets="recentPresets"
          @preset-saved="handlePresetSaved"
          @pending-approval="handlePendingApproval"
          @key-verified="rememberVerifiedGeneratedHashKey"
        />

        <RealtimeWorkspace
          v-else-if="activeSection === 'realtime'"
          :snapshot="reporterSnapshot"
        />

        <InspirationWorkspace
          v-else-if="activeSection === 'inspiration'"
          :config="config"
          :capabilities="capabilities"
          @pending-approval="handlePendingApproval"
          @key-verified="rememberVerifiedGeneratedHashKey"
        />
      </main>
    </div>

    <MobileTabbar
      v-if="isPhone"
      :visible-sections="visibleSections"
      :active-section="activeSection"
      @select="selectSection"
    />
  </div>
</template>
