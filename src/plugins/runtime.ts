// Runs plugin UI files inside the client. Stylesheets are linked after the
// client's own styles; scripts are ES modules whose default export receives a
// small API: named extension points, mount slots, settings, and the IPC Bridge.
// Everything is reloaded whenever the plugin folder changes (hot reload).

import { onBeforeUnmount, shallowReactive, watch } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import { i18n, normalizeLocale, type SupportedLocale } from "@/i18n";
import { listPlugins, pluginBridgeCall } from "@/lib/api";
import type { PluginInfo, PluginText } from "@/types";

const ASSET_PROTOCOL = "waken-plugin";
const BRIDGE_EVENT = "plugin-bridge";
const CHANGED_EVENT = "plugins-changed";

export const SLOT_NAMES = ["overview", "plugin-settings"] as const;
export type SlotName = (typeof SLOT_NAMES)[number];

/** What the overview shows for the current activity. */
export interface ActivityView {
  title: string;
  subtitle: string;
}

export interface PluginActivity {
  processName: string;
  processTitle: string;
  /** The "song - artist / source" line, empty when nothing plays. */
  media: string;
  metadata: Record<string, unknown>;
}

export interface ExtensionPoints {
  formatActivity: (activity: PluginActivity, view: ActivityView) => ActivityView;
}

type Render = (element: HTMLElement) => void | (() => void);
type Handler = (params: unknown) => void;

export interface WakenPluginApi {
  readonly id: string;
  readonly locale: SupportedLocale;
  /** Values of the plugin's settings form. */
  readonly settings: Record<string, unknown>;
  /** Picks the current locale from `{ "zh-CN": …, "en-US": … }`. */
  t(text: PluginText): string;
  override<K extends keyof ExtensionPoints>(name: K, fn: ExtensionPoints[K]): void;
  mount(slot: SlotName, render: Render): void;
  bridge: {
    /** Sends `{ id, method, params }` to the plugin's `on_message`; resolves with `result`. */
    call(method: string, params?: unknown): Promise<unknown>;
    /** Receives events the plugin sends with `waken_emit`; returns an unsubscribe function. */
    on(method: string, handler: Handler): () => void;
  };
}

interface Registration<T> {
  pluginId: string;
  value: T;
}

export const registry = shallowReactive({
  formatActivity: [] as Registration<ExtensionPoints["formatActivity"]>[],
  slots: [] as Registration<{ slot: SlotName; render: Render }>[],
  /** UI errors per plugin, shown in the plugin list. */
  errors: {} as Record<string, string>,
});

interface LoadedUi {
  cleanup: Array<() => void>;
  link?: HTMLLinkElement;
  handlers: Map<string, Set<Handler>>;
}

const loaded = new Map<string, LoadedUi>();
let generation = 0;
let requestId = 0;
let unlistenChanged: UnlistenFn | null = null;
let unlistenBridge: UnlistenFn | null = null;

function currentLocale(): SupportedLocale {
  return normalizeLocale(i18n.global.locale.value);
}

export function localize(text: PluginText | null | undefined): string {
  if (text == null) return "";
  if (typeof text === "string") return text;
  return text[currentLocale()] ?? Object.values(text)[0] ?? "";
}

/** Recorded after the current render, so computed values stay side-effect free. */
export function reportPluginError(pluginId: string, error: unknown) {
  queueMicrotask(() => {
    registry.errors = { ...registry.errors, [pluginId]: String(error) };
  });
}

export function formatActivity(activity: PluginActivity, view: ActivityView): ActivityView {
  return registry.formatActivity.reduce((current, { pluginId, value }) => {
    try {
      return value(activity, current);
    } catch (error) {
      reportPluginError(pluginId, error);
      return current;
    }
  }, view);
}

function assetUrl(pluginId: string, file: string, version: number) {
  return `${convertFileSrc("", ASSET_PROTOCOL)}${pluginId}/${file}?v=${version}`;
}

function createApi(plugin: PluginInfo, ui: LoadedUi): WakenPluginApi {
  return {
    id: plugin.id,
    get locale() {
      return currentLocale();
    },
    settings: { ...plugin.values },
    t: localize,
    override(name, fn) {
      if (name !== "formatActivity") throw new Error(`Unknown extension point: ${String(name)}`);
      registry.formatActivity = [...registry.formatActivity, { pluginId: plugin.id, value: fn }];
    },
    mount(slot, render) {
      if (!SLOT_NAMES.includes(slot)) throw new Error(`Unknown slot: ${slot}`);
      registry.slots = [...registry.slots, { pluginId: plugin.id, value: { slot, render } }];
    },
    bridge: {
      async call(method, params) {
        requestId += 1;
        const result = await pluginBridgeCall(plugin.id, { id: requestId, method, params: params ?? null });
        if (!result.success) throw new Error(result.error?.message);
        const response = result.data as { result?: unknown; error?: { message?: string } };
        if (response.error) throw new Error(response.error.message);
        return response.result;
      },
      on(method, handler) {
        const handlers = ui.handlers.get(method) ?? new Set<Handler>();
        handlers.add(handler);
        ui.handlers.set(method, handlers);
        return () => handlers.delete(handler);
      },
    },
  };
}

function unloadAll() {
  for (const ui of loaded.values()) {
    ui.cleanup.forEach((cleanup) => cleanup());
    ui.link?.remove();
  }
  loaded.clear();
  registry.formatActivity = [];
  registry.slots = [];
  registry.errors = {};
}

async function loadAll() {
  generation += 1;
  const version = generation;
  unloadAll();
  const result = await listPlugins();
  if (version !== generation || !result.success || !result.data) return;
  for (const plugin of result.data) {
    if (!plugin.enabled || !plugin.ui) continue;
    const ui: LoadedUi = { cleanup: [], handlers: new Map() };
    loaded.set(plugin.id, ui);
    if (plugin.ui.style) {
      const link = document.createElement("link");
      link.rel = "stylesheet";
      link.href = assetUrl(plugin.id, plugin.ui.style, version);
      link.dataset.plugin = plugin.id;
      document.head.append(link);
      ui.link = link;
    }
    if (plugin.ui.script) {
      try {
        const module = await import(/* @vite-ignore */ assetUrl(plugin.id, plugin.ui.script, version));
        const cleanup = module.default(createApi(plugin, ui));
        if (typeof cleanup === "function") ui.cleanup.push(cleanup);
      } catch (error) {
        reportPluginError(plugin.id, error);
      }
    }
  }
}

function routeBridgeEvent(payload: { plugin: string; message: { method?: string; params?: unknown } }) {
  const handlers = loaded.get(payload.plugin)?.handlers.get(String(payload.message.method));
  handlers?.forEach((handler) => handler(payload.message.params));
}

async function start() {
  unlistenChanged ??= await listen(CHANGED_EVENT, () => void loadAll());
  unlistenBridge ??= await listen<Parameters<typeof routeBridgeEvent>[0]>(BRIDGE_EVENT, ({ payload }) =>
    routeBridgeEvent(payload),
  );
  await loadAll();
}

function stop() {
  generation += 1;
  unloadAll();
  unlistenChanged?.();
  unlistenChanged = null;
  unlistenBridge?.();
  unlistenBridge = null;
}

/** Loads plugin UI while plugins are switched on in the saved settings. */
export function usePluginRuntime(enabled: () => boolean) {
  watch(enabled, (on) => void (on ? start() : stop()), { immediate: true });
  onBeforeUnmount(stop);
}
