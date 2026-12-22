import { computed, reactive, ref } from "vue";
import { useI18n } from "vue-i18n";
import { useToast } from "primevue/usetoast";

import {
  cancelImportQrCodeScan,
  getConnectionFieldIssues,
  parseImportedIntegrationConfig,
  scanImportQrCode,
} from "@/lib/api";
import { readDevicePlatform } from "@/lib/deviceInfo";
import { useBrowserAuthorization } from "@/features/settings/composables/useBrowserAuthorization";
import { createNotifier } from "@/lib/notify";
import type { ClientCapabilities, ClientConfig, DeviceType } from "@/types";

interface ConnectionPanelProps {
  modelValue: ClientConfig;
  capabilities: ClientCapabilities;
  variant?: "default" | "onboarding";
}

interface ConnectionPanelCallbacks {
  onUpdateModelValue: (value: ClientConfig) => void;
  onImported: (message: string) => void;
}

export function useConnectionPanel(
  props: ConnectionPanelProps,
  callbacks: ConnectionPanelCallbacks,
) {
  const { t } = useI18n();
  const toast = useToast();

  const importPayload = reactive({ text: "" });
  const qrScanInProgress = ref(false);
  const isNativeNotice = computed(() => !props.capabilities.realtimeReporter);
  const { notify } = createNotifier(toast, () => isNativeNotice.value);

  const fieldIssues = computed(() => getConnectionFieldIssues(props.modelValue));
  const reporterSupported = computed(() => props.capabilities.realtimeReporter);
  const qrScanSupported = computed(() => props.capabilities.qrImport);
  const isOnboarding = computed(() => props.variant === "onboarding");
  const currentGeneratedHashKey = computed(() => props.modelValue.generatedHashKey.trim());
  function updateField<K extends keyof ClientConfig>(key: K, value: ClientConfig[K]) {
    callbacks.onUpdateModelValue({
      ...props.modelValue,
      [key]: value,
    });
  }

  function inferMobileDeviceType(): DeviceType {
    if (typeof window === "undefined") {
      return "mobile";
    }
    return window.matchMedia("(max-width: 899px)").matches ? "mobile" : "tablet";
  }

  function toBaseUrl(reportEndpoint?: string) {
    if (!reportEndpoint) {
      return undefined;
    }
    return reportEndpoint.replace(/\/api\/activity\/?$/i, "").replace(/\/$/, "");
  }

  // On Android, use inferred mobile device type even if reporter is supported
  async function resolveDeviceType(): Promise<DeviceType> {
    const platform = await readDevicePlatform();
    return reporterSupported.value && platform !== "android" ? "desktop" : inferMobileDeviceType();
  }

  const authorization = useBrowserAuthorization({
    config: () => props.modelValue,
    deviceType: resolveDeviceType,
    onConnected: async (update) => {
      callbacks.onUpdateModelValue({ ...props.modelValue, ...update, deviceType: await resolveDeviceType() });
      const message = t("connectionPanel.authorize.connected", { device: update.device });
      callbacks.onImported(message);
      notify({ severity: "success", summary: message, detail: update.baseUrl, life: 3000 });
    },
    onFailed: (message) => {
      notify({ severity: "error", summary: t("connectionPanel.authorize.failed"), detail: message, life: 4000 });
    },
  });

  async function importConfig() {
    try {
      const parsed = await parseImportedIntegrationConfig(importPayload.text);
      const deviceType = await resolveDeviceType();
      callbacks.onUpdateModelValue({
        ...props.modelValue,
        baseUrl: toBaseUrl(parsed.reportEndpoint) ?? props.modelValue.baseUrl,
        apiToken: parsed.token ?? props.modelValue.apiToken,
        device: parsed.deviceName?.trim() || props.modelValue.device,
        deviceType,
      });
      callbacks.onImported(
        parsed.tokenName
          ? t("connectionPanel.notify.importedToken", { tokenName: parsed.tokenName })
          : t("connectionPanel.notify.importedConfig"),
      );
      notify({
        severity: "success",
        summary: t("connectionPanel.notify.importSuccess"),
        detail: toBaseUrl(parsed.reportEndpoint) ?? t("connectionPanel.notify.importSuccessDetail"),
        life: 3000,
      });
      importPayload.text = "";
    } catch (error) {
      notify({
        severity: "error",
        summary: t("connectionPanel.notify.importFailed"),
        detail: error instanceof Error ? error.message : t("connectionPanel.notify.importFailedDetail"),
        life: 4000,
      });
    }
  }

  async function scanImportConfigQr() {
    if (qrScanInProgress.value) {
      return;
    }

    qrScanInProgress.value = true;
    try {
      const text = await scanImportQrCode();
      if (!text) {
        return;
      }
      importPayload.text = text;
      await importConfig();
    } catch (error) {
      notify({
        severity: "error",
        summary: t("connectionPanel.notify.qrScanFailed"),
        detail: error instanceof Error ? error.message : t("connectionPanel.notify.qrScanFailedDetail"),
        life: 4000,
      });
    } finally {
      qrScanInProgress.value = false;
    }
  }

  async function cancelImportConfigQrScan() {
    await cancelImportQrCodeScan();
    qrScanInProgress.value = false;
  }

  return {
    authorization,
    cancelImportConfigQrScan,
    currentGeneratedHashKey,
    importConfig,
    importPayload,
    isOnboarding,
    fieldIssues,
    qrScanInProgress,
    qrScanSupported,
    reporterSupported,
    scanImportConfigQr,
    updateField,
  };
}
