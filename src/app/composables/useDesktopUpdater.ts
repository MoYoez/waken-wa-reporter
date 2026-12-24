import { watch, type Ref } from "vue";

import { checkAppUpdate } from "@/lib/api";
import type { NotifyPayload } from "@/lib/notify";
import type { ClientCapabilities, ClientConfig } from "@/types";

interface UseDesktopUpdaterOptions {
  t: (key: string, params?: Record<string, unknown>) => string;
  notify: (payload: NotifyPayload) => void;
  capabilities: Ref<ClientCapabilities>;
  persistedConfig: Ref<ClientConfig>;
  hydrated: Ref<boolean>;
}

/** Checks once at startup and only tells the user; installing is up to them on the About card. */
export function useDesktopUpdater(options: UseDesktopUpdaterOptions) {
  let checked = false;
  let checking = false;

  async function checkForUpdate() {
    if (checked || checking || !options.hydrated.value || !options.capabilities.value.updater) {
      return;
    }

    checked = true;
    checking = true;

    try {
      const checkResult = await checkAppUpdate(options.persistedConfig.value.updateChannel);
      if (!checkResult.success) {
        throw new Error(checkResult.error?.message || options.t("app.notify.updateFailedDetail"));
      }
      const update = checkResult.data;
      if (!update?.available || !update.version) {
        return;
      }

      options.notify({
        severity: "info",
        summary: options.t("app.notify.updateAvailable", { version: update.version }),
        detail: options.t("app.notify.updateAvailableDetail"),
        life: 8000,
      });
    } catch (error) {
      options.notify({
        severity: "warn",
        summary: options.t("app.notify.updateCheckFailed"),
        detail: error instanceof Error ? error.message : options.t("app.notify.updateFailedDetail"),
        life: 6000,
      });
    } finally {
      checking = false;
    }
  }

  watch(
    () => [options.hydrated.value, options.capabilities.value.updater] as const,
    () => {
      void checkForUpdate();
    },
    { immediate: true },
  );
}
