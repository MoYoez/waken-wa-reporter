<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import Button from "primevue/button";
import { PanelLeftClose, PanelLeftOpen, SlidersHorizontal } from "@lucide/vue";

import type { AppSection, PluginNavItem, SectionNavItem } from "@/app/types";

const COLLAPSED_STORAGE_KEY = "waken-wa:sidebar-collapsed";

const props = defineProps<{
  visibleSections: SectionNavItem[];
  activeSection: AppSection;
  pluginTabs: PluginNavItem[];
  activePluginId: string | null;
  readiness: boolean;
  reporterSupported: boolean;
  reporterRunning: boolean;
}>();

const emit = defineEmits<{
  select: [section: AppSection];
  selectPlugin: [pluginId: string];
}>();

const { t } = useI18n();

const collapsed = ref(localStorage.getItem(COLLAPSED_STORAGE_KEY) === "1");
watch(collapsed, (value) => localStorage.setItem(COLLAPSED_STORAGE_KEY, value ? "1" : "0"));

const toggleLabel = computed(() => (collapsed.value ? t("app.sidebar.expand") : t("app.sidebar.collapse")));
const status = computed(() => {
  if (!props.readiness) return { tone: "warn", label: t("app.status.setupRequired") };
  if (!props.reporterSupported) return { tone: "ok", label: t("app.status.ready") };
  return props.reporterRunning
    ? { tone: "ok", label: t("app.status.syncing") }
    : { tone: "off", label: t("app.status.paused") };
});
</script>

<template>
  <aside class="app-sidebar" :class="{ collapsed }">
    <div class="brand-block">
      <h1 v-if="!collapsed">Waken-Wa</h1>
      <Button
        v-tooltip.right="toggleLabel"
        severity="secondary"
        text
        rounded
        size="small"
        :aria-label="toggleLabel"
        @click="collapsed = !collapsed"
      >
        <template #icon>
          <PanelLeftOpen v-if="collapsed" :size="18" />
          <PanelLeftClose v-else :size="18" />
        </template>
      </Button>
    </div>

    <nav class="nav-stack">
      <template v-for="section in visibleSections" :key="section.key">
        <button
          v-tooltip.right="{ value: section.title, disabled: !collapsed }"
          class="nav-item"
          :class="{
            active:
              section.key === activeSection &&
              (section.key !== 'extensions' || activePluginId === null),
          }"
          type="button"
          :aria-label="section.title"
          @click="emit('select', section.key)"
        >
          <component :is="section.icon" :size="18" />
          <span v-if="!collapsed">{{ section.title }}</span>
        </button>

        <div
          v-if="section.key === 'extensions' && pluginTabs.length"
          class="nav-sub-stack"
          :aria-label="t('settings.plugins.settings')"
        >
          <button
            v-for="plugin in pluginTabs"
            :key="plugin.id"
            v-tooltip.right="{ value: plugin.title, disabled: !collapsed }"
            class="nav-item nav-item--sub"
            :class="{
              active: activeSection === 'extensions' && activePluginId === plugin.id,
            }"
            type="button"
            :aria-label="plugin.title"
            @click="emit('selectPlugin', plugin.id)"
          >
            <SlidersHorizontal :size="15" />
            <span v-if="!collapsed">{{ plugin.title }}</span>
          </button>
        </div>
      </template>
    </nav>

    <div class="sidebar-status">
      <span
        v-tooltip.right="{ value: status.label, disabled: !collapsed }"
        class="status"
        :data-tone="status.tone"
      >
        <span v-if="!collapsed">{{ status.label }}</span>
      </span>
    </div>
  </aside>
</template>
