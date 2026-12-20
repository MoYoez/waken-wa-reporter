<script setup lang="ts">
import { useI18n } from "vue-i18n";

import { formatCompactDateTime } from "@/lib/dateTime";
import type { RecentPreset } from "@/types";

defineProps<{
  recentPresets: RecentPreset[];
}>();

defineEmits<{
  selectPreset: [preset: RecentPreset];
}>();

const { t, locale } = useI18n();
</script>

<template>
  <section v-if="recentPresets.length" class="panel">
    <div class="panel-heading">
      <h3>{{ t("activity.recent") }}</h3>
    </div>
    <div class="preset-grid">
      <button
        v-for="preset in recentPresets"
        :key="`${preset.process_name}-${preset.lastUsedAt}`"
        class="preset-card"
        type="button"
        @click="$emit('selectPreset', preset)"
      >
        <strong>{{ preset.process_name }}</strong>
        <span v-if="preset.process_title">{{ preset.process_title }}</span>
        <small>{{ formatCompactDateTime(preset.lastUsedAt, locale, preset.lastUsedAt) }}</small>
      </button>
    </div>
  </section>
</template>
