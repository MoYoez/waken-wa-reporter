import { onBeforeUnmount, onMounted, type Ref } from "vue";
import { toggleDevtools } from "@/lib/api";
import type { ClientCapabilities, ClientConfig } from "@/types";
import type { UnlistenFn } from "@tauri-apps/api/event";

interface UseAppShellLifecycleOptions {
  capabilities: Ref<ClientCapabilities>;
  config: Ref<ClientConfig>;
  syncViewportWidth: (width: number) => void;
  syncReporterPolling: () => void;
  shouldPollReporterSnapshot: () => boolean;
  refreshReporterSnapshot: (restore?: "resume") => Promise<void>;
  bootstrapAppShell: () => Promise<UnlistenFn | undefined>;
  stopAllPolling: () => void;
}

export function useAppShellLifecycle(options: UseAppShellLifecycleOptions) {
  let unlistenSingleInstance: UnlistenFn | undefined;

  function onViewportResize() {
    options.syncViewportWidth(window.innerWidth);
  }

  function onKeyDown(event: KeyboardEvent) {
    if (!options.capabilities.value.devtools || !options.config.value.devtoolsEnabled) {
      return;
    }
    const isF12 = event.key === "F12";
    const isInspectorShortcut =
      (event.ctrlKey || event.metaKey)
      && (event.shiftKey || event.altKey)
      && event.key.toLowerCase() === "i";
    if (!isF12 && !isInspectorShortcut) {
      return;
    }
    event.preventDefault();
    void toggleDevtools();
  }

  function onVisibilityChange() {
    options.syncReporterPolling();

    if (options.capabilities.value.persistentNotification && document.visibilityState === "visible") {
      void options.refreshReporterSnapshot("resume");
    } else if (options.shouldPollReporterSnapshot()) {
      void options.refreshReporterSnapshot();
    }

  }

  onMounted(async () => {
    options.syncViewportWidth(window.innerWidth);
    window.addEventListener("resize", onViewportResize);
    window.addEventListener("keydown", onKeyDown);
    document.addEventListener("visibilitychange", onVisibilityChange);
    unlistenSingleInstance = await options.bootstrapAppShell();
  });

  onBeforeUnmount(() => {
    window.removeEventListener("resize", onViewportResize);
    window.removeEventListener("keydown", onKeyDown);
    document.removeEventListener("visibilitychange", onVisibilityChange);
    options.stopAllPolling();
    unlistenSingleInstance?.();
    unlistenSingleInstance = undefined;
  });
}
