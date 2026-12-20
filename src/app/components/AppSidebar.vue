<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import Button from "primevue/button";
import { PanelLeftClose, PanelLeftOpen } from "@lucide/vue";

import type { AppSection, SectionNavItem } from "@/app/types";

const COLLAPSED_STORAGE_KEY = "waken-wa:sidebar-collapsed";

const props = defineProps<{
  visibleSections: SectionNavItem[];
  activeSection: AppSection;
  readiness: boolean;
  reporterSupported: boolean;
  reporterRunning: boolean;
}>();

const emit = defineEmits<{
  select: [section: AppSection];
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
      <button
        v-for="section in visibleSections"
        :key="section.key"
        v-tooltip.right="{ value: section.title, disabled: !collapsed }"
        class="nav-item"
        :class="{ active: section.key === activeSection }"
        type="button"
        :aria-label="section.title"
        @click="emit('select', section.key)"
      >
        <component :is="section.icon" :size="18" />
        <span v-if="!collapsed">{{ section.title }}</span>
      </button>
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
