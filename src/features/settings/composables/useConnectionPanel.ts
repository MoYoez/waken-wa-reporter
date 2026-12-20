import { computed, reactive, ref } from "vue";
import { useI18n } from "vue-i18n";
import { useToast } from "primevue/usetoast";

import {
  cancelImportQrCodeScan,
  parseImportedIntegrationConfig,
  scanImportQrCode,
  validateConfig,
} from "@/lib/api";
import { readDevicePlatform } from "@/lib/deviceInfo";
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

  const issues = computed(() => validateConfig(props.modelValue, props.capabilities));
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

  async function importConfig() {
    try {
      const parsed = await parseImportedIntegrationConfig(importPayload.text);
      // On Android, use inferred mobile device type even if reporter is supported
      const platform = await readDevicePlatform();
      const deviceType = (reporterSupported.value && platform !== "android")
        ? "desktop"
        : inferMobileDeviceType();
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
    cancelImportConfigQrScan,
    currentGeneratedHashKey,
    importConfig,
    importPayload,
    isOnboarding,
    issues,
    qrScanInProgress,
    qrScanSupported,
    reporterSupported,
    scanImportConfigQr,
    updateField,
  };
}
