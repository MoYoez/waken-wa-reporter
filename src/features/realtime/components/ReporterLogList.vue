<script setup lang="ts">
import { useI18n } from "vue-i18n";

import { formatCompactDateTime } from "@/lib/dateTime";
import { resolveReporterLogDetail, resolveReporterLogTitle } from "@/lib/reporterLogText";
import type { ReporterLogEntry } from "@/types";

defineProps<{
  logs: ReporterLogEntry[];
}>();

const emit = defineEmits<{
  open: [log: ReporterLogEntry];
}>();

const { t, locale } = useI18n();

const LEVEL_TONES: Record<ReporterLogEntry["level"], string> = {
  success: "ok",
  info: "off",
  warn: "warn",
  error: "bad",
};

function translateText(key: string, params?: Record<string, unknown> | null) {
  return params ? t(key, params) : t(key);
}
</script>

<template>
  <div class="log-list">
    <button
      v-for="log in logs"
      :key="log.id"
      class="log-row"
      type="button"
      @click="emit('open', log)"
    >
      <span class="log-time">{{ formatCompactDateTime(log.timestamp, locale, log.timestamp) }}</span>
      <span class="status log-title" :data-tone="LEVEL_TONES[log.level]">
        <span>{{ resolveReporterLogTitle(log, translateText) }}</span>
      </span>
      <p class="log-detail">{{ resolveReporterLogDetail(log, translateText) }}</p>
    </button>
  </div>
</template>
