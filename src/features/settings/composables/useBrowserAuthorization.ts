import { onBeforeUnmount, ref } from "vue";
import { getVersion } from "@tauri-apps/api/app";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useI18n } from "vue-i18n";

import { exchangeReporterAuthorization, startReporterAuthorization } from "@/lib/api";
import type { ClientConfig, DeviceType } from "@/types";

/** Exchange answers for requests that can no longer complete. */
const FAILURE_KEYS: Record<number, string> = { 403: "denied", 404: "invalid", 409: "used", 410: "expired" };

type ConnectedConfig = Pick<ClientConfig, "baseUrl" | "apiToken" | "device">;

/**
 * Browser authorization: ask the site for a request, open its approval page, and poll until an
 * admin approves. The site then creates a token for this device and returns it once.
 */
export function useBrowserAuthorization(options: {
  config: () => ClientConfig;
  deviceType: () => Promise<DeviceType>;
  onConnected: (update: ConnectedConfig) => void;
  onFailed: (message: string) => void;
}) {
  const { t } = useI18n();
  const userCode = ref<string | null>(null);
  const starting = ref(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let session = 0;

  function cancel() {
    session += 1;
    clearTimeout(timer);
    userCode.value = null;
  }

  async function start() {
    const config = options.config();
    if (!config.baseUrl.trim() || !config.device.trim()) {
      options.onFailed(t("connectionPanel.authorize.missingFields"));
      return;
    }
    cancel();
    const current = session;
    starting.value = true;
    const started = await startReporterAuthorization(
      config,
      await options.deviceType(),
      `Waken-Wa Reporter ${await getVersion()}`,
    );
    starting.value = false;
    if (!started.success || !started.data) {
      options.onFailed(started.error?.message ?? t("connectionPanel.authorize.failed"));
      return;
    }
    const { requestCode, userCode: code, authorizeUrl, expiresAt, interval } = started.data;
    userCode.value = code;
    await openUrl(authorizeUrl);

    const poll = async () => {
      if (current !== session) return;
      if (Date.now() > Date.parse(expiresAt)) {
        cancel();
        options.onFailed(t("connectionPanel.authorize.expired"));
        return;
      }
      const result = await exchangeReporterAuthorization(config, requestCode);
      if (current !== session) return;
      if (result.success && result.data?.status === "approved") {
        cancel();
        options.onConnected({
          baseUrl: (result.data.endpoint ?? "").replace(/\/api\/activity\/?$/i, ""),
          apiToken: result.data.apiKey ?? "",
          device: result.data.deviceName ?? config.device,
        });
        return;
      }
      if (result.success) {
        timer = setTimeout(poll, interval * 1000);
        return;
      }
      cancel();
      const key = FAILURE_KEYS[result.status];
      options.onFailed(key ? t(`connectionPanel.authorize.${key}`) : (result.error?.message ?? t("connectionPanel.authorize.failed")));
    };
    timer = setTimeout(poll, interval * 1000);
  }

  onBeforeUnmount(cancel);
  return { cancel, start, starting, userCode };
}
