import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { useToast } from "primevue/usetoast";

import { useAppShellBootstrap } from "@/app/composables/useAppShellBootstrap";
import { useAppShellDeepLinks } from "@/app/composables/useAppShellDeepLinks";
import { useAppShellDerivedState } from "@/app/composables/useAppShellDerivedState";
import { useAppShellLifecycle } from "@/app/composables/useAppShellLifecycle";
import { useAppShellNavigation } from "@/app/composables/useAppShellNavigation";
import { useAppShellPersistence } from "@/app/composables/useAppShellPersistence";
import { useAppShellRecentPresets } from "@/app/composables/useAppShellRecentPresets";
import { useAppShellState } from "@/app/composables/useAppShellState";
import { useAppShellRuntime } from "@/app/composables/useAppShellRuntime";
import { useAppShellViewport } from "@/app/composables/useAppShellViewport";
import { useAppShellWatchers } from "@/app/composables/useAppShellWatchers";
import { useAndroidReporterNotification } from "@/app/composables/useAndroidReporterNotification";
import { useDesktopUpdater } from "@/app/composables/useDesktopUpdater";
import { resolveApiErrorMessage } from "@/lib/localizedText";
import { createNotifier } from "@/lib/notify";

export function useAppShell() {
  const { t, locale } = useI18n();
  const toast = useToast();

  const {
    capabilities,
    config,
    currentLocale,
    existingReporterConfig,
    hydrated,
    importingReporterConfig,
    lastMobileConnectivitySignature,
    lastPendingApprovalSeen,
    localeSaving,
    mobileConnectivity,
    onboardingDismissed,
    onboardingDraftConfig,
    onboardingSetupMode,
    pendingApprovalDialogVisible,
    persistedConfig,
    recentPresets,
    reporterBusy,
    reporterConfigPromptHandled,
    reporterSnapshot,
    restartingApp,
    startupLocale,
    verifiedGeneratedHashKey,
  } = useAppShellState(locale.value, t("app.mobileConnectivity.pending"));

  const {
    autostartSupported,
    isNativeNotice,
    localeRestartRequired,
    readiness,
    reporterSupported,
    settingsRestarting,
    shouldShowOnboarding,
  } = useAppShellDerivedState({
    capabilities,
    config,
    currentLocale,
    hydrated,
    localeSaving,
    onboardingDismissed,
    restartingApp,
    startupLocale,
  });
  const { notify } = createNotifier(toast, () => isNativeNotice.value);

  const { activeSection, visibleSections, ensureVisibleSection, selectSection } = useAppShellNavigation({
    t: translateText,
    reporterSupported,
  });
  const hasPendingSettingsChanges = computed(() => {
    const current = JSON.stringify(normalizeConfigByCapabilities(config.value));
    const persisted = JSON.stringify(normalizeConfigByCapabilities(persistedConfig.value));
    return current !== persisted;
  });

  function translateText(key: string, params?: Record<string, unknown>) {
    return params ? t(key, params) : t(key);
  }

  function apiErrorDetail(
    error: { message?: string; code?: string | null; params?: Record<string, unknown> | null } | null | undefined,
    fallback: string,
  ) {
    return resolveApiErrorMessage(error, translateText, fallback);
  }

  const { inferMobileDeviceType, isPhone, syncDeviceTypeByViewport, syncViewportWidth } = useAppShellViewport({
    reporterSupported,
    config,
    onboardingDraftConfig,
  });

  const {
    applyLocale,
    applySettingsChanges,
    closeOnboarding,
    completeOnboardingSetup,
    handleRestartApp,
    hydrateDeviceNameFromSystem,
    normalizeConfigByCapabilities,
    notifyImport,
    persistAppState,
    rememberVerifiedGeneratedHashKey,
    resolveAutostartConfig,
    revertPendingSettings,
    skipExistingReporterConfig,
    startSetup,
    updateConfig,
    updateOnboardingDraftConfig,
    useExistingReporterConfig,
  } = useAppShellPersistence({
    t: translateText,
    notify,
    config,
    persistedConfig,
    onboardingDraftConfig,
    recentPresets,
    currentLocale,
    hydrated,
    onboardingDismissed,
    onboardingSetupMode,
    reporterConfigPromptHandled,
    importingReporterConfig,
    existingReporterConfig,
    verifiedGeneratedHashKey,
    localeSaving,
    restartingApp,
    reporterSupported,
    autostartSupported,
    localeRestartRequired,
    inferMobileDeviceType,
  });

  const {
    closePendingApprovalDialog,
    handlePendingApproval,
    handleStartReporter,
    handleStopReporter,
    refreshReporterSnapshot,
    runMobileConnectivityProbe,
    shouldPollReporterSnapshot,
    stopAllPolling,
    syncReporterPolling,
  } = useAppShellRuntime({
    t: translateText,
    notify,
    apiErrorDetail,
    config,
    activeSection,
    reporterBusy,
    mobileConnectivity,
    reporterSnapshot,
    pendingApprovalDialogVisible,
    lastMobileConnectivitySignature,
    reporterSupported,
    readiness,
    rememberVerifiedGeneratedHashKey,
  });

  useAndroidReporterNotification({
    t: translateText,
    capabilities,
    config,
    hydrated,
    readiness,
    reporterBusy,
    reporterSnapshot,
    reporterSupported,
    handleStartReporter,
    handleStopReporter,
  });

  useDesktopUpdater({
    t: translateText,
    notify,
    capabilities,
    hydrated,
  });

  const { bootstrapAppShell } = useAppShellBootstrap({
    t: translateText,
    locale,
    notify,
    capabilities,
    config,
    persistedConfig,
    onboardingDraftConfig,
    recentPresets,
    currentLocale,
    startupLocale,
    hydrated,
    onboardingDismissed,
    reporterConfigPromptHandled,
    existingReporterConfig,
    verifiedGeneratedHashKey,
    reporterSnapshot,
    reporterSupported,
    readiness,
    applyLocale,
    resolveAutostartConfig,
    normalizeConfigByCapabilities,
    persistAppState,
    hydrateDeviceNameFromSystem,
    ensureVisibleSection,
    syncDeviceTypeByViewport,
    refreshReporterSnapshot,
    syncReporterPolling,
    handleStartReporter,
  });

  const { initializeDeepLinks } = useAppShellDeepLinks({
    t: translateText,
    notify,
    config,
    onboardingDraftConfig,
    onboardingDismissed,
    onboardingSetupMode,
    reporterConfigPromptHandled,
    reporterSupported,
    normalizeConfigByCapabilities,
    inferMobileDeviceType,
    selectSection,
  });

  async function bootstrapAppShellWithDeepLinks() {
    const unlistenSingleInstance = await bootstrapAppShell();
    const unlistenDeepLinks = await initializeDeepLinks();
    return () => {
      unlistenDeepLinks?.();
      unlistenSingleInstance?.();
    };
  }

  const { handlePresetSaved } = useAppShellRecentPresets({
    persistAppState,
    recentPresets,
  });

  useAppShellWatchers({
    locale,
    currentLocale,
    hydrated,
    capabilities,
    config,
    activeSection,
    visibleSections,
    reporterSupported,
    readiness,
    reporterSnapshot,
    pendingApprovalDialogVisible,
    lastPendingApprovalSeen,
    ensureVisibleSection,
    syncDeviceTypeByViewport,
    syncReporterPolling,
    refreshReporterSnapshot,
    runMobileConnectivityProbe,
  });

  useAppShellLifecycle({
    syncViewportWidth,
    syncReporterPolling,
    shouldPollReporterSnapshot,
    refreshReporterSnapshot,
    bootstrapAppShell: bootstrapAppShellWithDeepLinks,
    stopAllPolling,
  });

  return {
    activeSection,
    persistedConfig,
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
  };
}
