<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";

import { registry, reportPluginError, type SlotName } from "@/plugins/runtime";

const props = defineProps<{
  name: SlotName;
  /** Only this plugin's mounts, for per-plugin slots such as `plugin-settings`. */
  pluginId?: string;
}>();

const root = ref<HTMLElement | null>(null);
let cleanups: Array<() => void> = [];

function clear() {
  cleanups.forEach((cleanup) => cleanup());
  cleanups = [];
  root.value?.replaceChildren();
}

function render() {
  clear();
  for (const { pluginId, value } of registry.slots) {
    if (value.slot !== props.name || (props.pluginId && pluginId !== props.pluginId)) continue;
    const element = document.createElement("div");
    element.dataset.plugin = pluginId;
    root.value!.append(element);
    try {
      const cleanup = value.render(element);
      if (typeof cleanup === "function") cleanups.push(cleanup);
    } catch (error) {
      reportPluginError(pluginId, error);
    }
  }
}

watch(
  () => registry.slots,
  () => void nextTick(render),
);
onMounted(render);
onBeforeUnmount(clear);
</script>

<template>
  <div ref="root" class="plugin-slot" />
</template>
