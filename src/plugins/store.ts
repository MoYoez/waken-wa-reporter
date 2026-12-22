import { computed, onBeforeUnmount, ref, watch } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import { listPlugins } from "@/lib/api";
import type { PluginInfo } from "@/types";

const PLUGINS_CHANGED_EVENT = "plugins-changed";

const plugins = ref<PluginInfo[]>([]);

export function setInstalledPlugins(list: PluginInfo[]) {
  plugins.value = list;
}

export async function refreshInstalledPlugins() {
  const result = await listPlugins();
  if (result.success && result.data) {
    plugins.value = result.data;
  }
  return result;
}

export function isPluginConfigurable(plugin: PluginInfo): boolean {
  return plugin.enabled && (plugin.settings.length > 0 || Boolean(plugin.ui?.script));
}

export const installedPlugins = plugins;

export const configurablePlugins = computed(() =>
  plugins.value.filter(isPluginConfigurable),
);

/** Keeps the shared plugin list in sync with backend reloads while plugins are supported. */
export function usePluginsSync(supported: () => boolean) {
  let unlisten: UnlistenFn | null = null;

  async function start() {
    await refreshInstalledPlugins();
    try {
      unlisten ??= await listen(PLUGINS_CHANGED_EVENT, () => void refreshInstalledPlugins());
    } catch {
      // Browser preview without Tauri runtime.
    }
  }

  function stop() {
    unlisten?.();
    unlisten = null;
  }

  watch(supported, (ok) => void (ok ? start() : stop()), { immediate: true });
  onBeforeUnmount(stop);
}
