<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { ScrollText } from "@lucide/vue";
import { useI18n } from "vue-i18n";
import Dialog from "primevue/dialog";
import Paginator from "primevue/paginator";

import ReporterLogList from "@/features/realtime/components/ReporterLogList.vue";
import { formatOptionalDateTime } from "@/lib/dateTime";
import { resolveReporterLogDetail, resolveReporterLogTitle } from "@/lib/reporterLogText";
import type { ReporterLogEntry, RealtimeReporterSnapshot } from "@/types";

const PAGE_SIZE = 15;

const props = defineProps<{
  snapshot: RealtimeReporterSnapshot;
}>();

const { t, locale } = useI18n();

const selectedLog = ref<ReporterLogEntry | null>(null);
const first = ref(0);

const pagedLogs = computed(() => props.snapshot.logs.slice(first.value, first.value + PAGE_SIZE));
const selectedLogPayloadText = computed(() =>
  selectedLog.value?.payload ? JSON.stringify(selectedLog.value.payload, null, 2) : "",
);

function translateText(key: string, params?: Record<string, unknown> | null) {
  return params ? t(key, params) : t(key);
}

watch(
  () => props.snapshot.logs.length,
  (length) => {
    if (first.value >= length) {
      first.value = Math.max(0, Math.floor(Math.max(length - 1, 0) / PAGE_SIZE) * PAGE_SIZE);
    }
  },
);
</script>

<template>
  <div class="workspace-grid">
    <header class="page-header">
      <h2>{{ t("app.sections.realtime.title") }}</h2>
      <div class="page-actions">
        <span class="status-pill" :data-tone="snapshot.running ? 'ok' : 'off'">
          {{ snapshot.running ? t("app.status.syncing") : t("app.status.paused") }}
        </span>
      </div>
    </header>

    <section class="ui-section panel">
      <div class="panel-heading">
        <div class="card-title-group">
          <span class="card-icon"><ScrollText :size="16" /></span>
          <h3>{{ t("app.sections.realtime.title") }}</h3>
        </div>
        <small v-if="snapshot.logs.length">{{ snapshot.logs.length }}</small>
      </div>
      <div class="surface-group">
        <template v-if="snapshot.logs.length">
          <ReporterLogList :logs="pagedLogs" @open="selectedLog = $event" />
          <Paginator
            v-if="snapshot.logs.length > PAGE_SIZE"
            :first="first"
            :rows="PAGE_SIZE"
            :total-records="snapshot.logs.length"
            template="PrevPageLink CurrentPageReport NextPageLink"
            current-page-report-template="{first} - {last} / {totalRecords}"
            @page="first = $event.first"
          />
        </template>
        <p v-else class="muted-copy">{{ t("realtime.empty") }}</p>
      </div>
    </section>

    <Dialog
      :visible="!!selectedLog"
      modal
      dismissable-mask
      :draggable="false"
      :header="selectedLog ? resolveReporterLogTitle(selectedLog, translateText) : ''"
      style="width: min(720px, calc(100vw - 24px))"
      @update:visible="(value) => !value && (selectedLog = null)"
    >
      <div v-if="selectedLog" class="log-dialog-content">
        <div class="log-dialog-meta">
          <small>{{ formatOptionalDateTime(selectedLog.timestamp, locale, selectedLog.timestamp) }}</small>
        </div>
        <p class="log-detail">{{ resolveReporterLogDetail(selectedLog, translateText) }}</p>
        <details v-if="selectedLog.payload" class="payload-preview-disclosure">
          <summary>
            <span>{{ t("realtime.rawResponse") }}</span>
            <code>JSON</code>
          </summary>
          <pre class="payload-preview">{{ selectedLogPayloadText }}</pre>
        </details>
      </div>
    </Dialog>
  </div>
</template>
