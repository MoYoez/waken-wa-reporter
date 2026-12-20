import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { useToast } from "primevue/usetoast";

import { resolveApiErrorMessage } from "@/lib/localizedText";
import { createNotifier } from "@/lib/notify";
import type { ClientCapabilities, ClientConfig } from "@/types";
import { useSettingsWorkspaceSelfTest } from "@/features/settings/composables/useSettingsWorkspaceSelfTest";

interface SettingsWorkspaceProps {
  modelValue: ClientConfig;
  capabilities: ClientCapabilities;
}

interface SettingsWorkspaceCallbacks {
  onUpdateModelValue: (value: ClientConfig) => void;
}

export function useSettingsWorkspace(
  props: SettingsWorkspaceProps,
  callbacks: SettingsWorkspaceCallbacks,
) {
  const { t } = useI18n();
  const toast = useToast();

  const reporterSupported = computed(() => props.capabilities.realtimeReporter);
  const selfTestSupported = computed(() => props.capabilities.platformSelfTest);
  const autostartSupported = computed(() => props.capabilities.autostart);
  const isNativeNotice = computed(() => !props.capabilities.realtimeReporter);
  const { notify } = createNotifier(toast, () => isNativeNotice.value);
  const {
    accessibilityPermissionLoading,
    isAndroid,
    androidPermissionStatus,
    handleOpenAndroidBatterySettings,
    androidNotificationPermissionLoading,
    androidReporterNotificationPermissionGranted,
    handleRequestAndroidReporterNotificationPermission,
    handleRequestPermission,
    handleSelfTest,
    refreshAndroidReporterNotificationPermission,
    refreshAndroidPermissionStatus,
    selfTestCards,
    selfTestLoading,
    selfTestPlatformHintKey,
  } = useSettingsWorkspaceSelfTest({
    apiErrorDetail,
    notify,
    t: translateText,
  });

  function updateFields(patch: Partial<ClientConfig>) {
    callbacks.onUpdateModelValue({
      ...props.modelValue,
      ...patch,
    });
  }

  function updateField<K extends keyof ClientConfig>(key: K, value: ClientConfig[K]) {
    updateFields({ [key]: value } as Partial<ClientConfig>);
  }

  function translateText(key: string, params?: Record<string, unknown>) {
    return params ? t(key, params) : t(key);
  }

  function apiErrorDetail(
    error: { message?: string; code?: string | null; params?: Record<string, unknown> | null } | null | undefined,
    fallback: string,
  ) {
    return resolveApiErrorMessage(error, translateText, fallback);
  }

  return {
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
  };
}
