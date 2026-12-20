<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import Button from "primevue/button";
import Message from "primevue/message";
import { Headphones, Pause, Play, RefreshCw } from "@lucide/vue";

import ReporterLogList from "@/features/realtime/components/ReporterLogList.vue";
import PluginSlot from "@/plugins/PluginSlot.vue";
import { formatActivity } from "@/plugins/runtime";
import { formatCompactDateTime } from "@/lib/dateTime";
import type {
  ActivityMedia,
  ClientCapabilities,
  ClientConfig,
  MobileConnectivityState,
  RealtimeReporterSnapshot,
} from "@/types";

const RECENT_LOG_COUNT = 5;

const props = defineProps<{
  config: ClientConfig;
  readiness: boolean;
  capabilities: ClientCapabilities;
  mobileConnectivity: MobileConnectivityState;
  reporterSnapshot: RealtimeReporterSnapshot;
  reporterBusy: boolean;
}>();

defineEmits<{
  startReporter: [];
  stopReporter: [];
  retryMobileConnectivity: [];
  openLogs: [];
}>();

const { t, locale } = useI18n();

const reporterSupported = computed(() => props.capabilities.realtimeReporter);
const recentLogs = computed(() => props.reporterSnapshot.logs.slice(0, RECENT_LOG_COUNT));
const none = computed(() => t("overview.none"));
const siteLabel = computed(() => props.config.baseUrl.replace(/^https?:\/\//i, "").replace(/\/$/, "") || none.value);

const activity = computed(() => props.reporterSnapshot.currentActivity);
const nowMedia = computed(() => {
  const metadata = activity.value?.metadata;
  const media = metadata?.media as ActivityMedia | undefined;
  if (!media?.title) return "";
  const artist = media.singer || media.artist;
  const source = String(metadata?.play_source_name ?? metadata?.play_source ?? "").trim();
  return [artist ? `${media.title} - ${artist}` : media.title, source].filter(Boolean).join(" / ");
});

/** The current activity as plugins render it (`formatActivity` extension point). */
const nowView = computed(() => {
  const view = {
    title: activity.value?.processName || t("overview.now.idle"),
    subtitle: activity.value?.processTitle ?? "",
  };
  if (!activity.value) return view;
  return formatActivity(
    {
      processName: activity.value.processName ?? "",
      processTitle: activity.value.processTitle ?? "",
      media: nowMedia.value,
      metadata: activity.value.metadata ?? {},
    },
    view,
  );
});
const nowTitle = computed(() => {
  if (!props.reporterSnapshot.running) return t("overview.now.paused");
  if (activity.value?.screenLocked === true) return t("overview.now.screenLocked");
  if (activity.value?.screenInteractive === false) return t("overview.now.screenInactive");
  return nowView.value.title;
});

const performanceLabel = computed(() => {
  const { performanceMode, pollIntervalMs } = props.config;
  return performanceMode === "custom"
    ? t("overview.stats.customInterval", { seconds: pollIntervalMs / 1000 })
    : t(`connectionPanel.performance.options.${performanceMode}`);
});

const connectivity = computed(() => {
  const state = props.mobileConnectivity;
  if (state.checking) return { tone: "off", label: t("app.mobileConnectivity.checking") };
  if (state.ok === true) return { tone: "ok", label: state.summary };
  if (state.checked) return { tone: "warn", label: state.summary };
  return { tone: "off", label: state.summary || t("app.mobileConnectivity.pending") };
});
</script>

<template>
  <div class="workspace-grid">
    <header class="page-header">
      <h2>{{ t("app.sections.overview.title") }}</h2>
      <div class="page-actions">
        <template v-if="reporterSupported">
          <Button
            v-if="reporterSnapshot.running"
            :label="t('overview.stop')"
            severity="secondary"
            :loading="reporterBusy"
            @click="$emit('stopReporter')"
          >
            <template #icon><Pause :size="16" /></template>
          </Button>
          <Button
            v-else
            :label="t('overview.start')"
            :loading="reporterBusy"
            :disabled="!readiness"
            @click="$emit('startReporter')"
          >
            <template #icon><Play :size="16" /></template>
          </Button>
        </template>
        <Button
          v-else
          :label="t('overview.retry')"
          severity="secondary"
          :loading="mobileConnectivity.checking"
          :disabled="!readiness"
          @click="$emit('retryMobileConnectivity')"
        >
          <template #icon><RefreshCw :size="16" /></template>
        </Button>
      </div>
    </header>

    <div class="message-stack">
      <Message v-if="!readiness" severity="warn" :closable="false">
        {{ t("overview.setupRequired") }}
      </Message>
      <Message v-if="reporterSupported && reporterSnapshot.lastError" severity="error" :closable="false">
        {{ reporterSnapshot.lastError }}
      </Message>
      <Message
        v-if="!reporterSupported && mobileConnectivity.checked && mobileConnectivity.ok !== true && mobileConnectivity.detail"
        severity="warn"
        :closable="false"
      >
        {{ mobileConnectivity.detail }}
      </Message>
    </div>

    <section v-if="reporterSupported" class="now">
      <strong>{{ nowTitle }}</strong>
      <span v-if="reporterSnapshot.running && nowView.subtitle">{{ nowView.subtitle }}</span>
      <span v-if="reporterSnapshot.running && nowMedia" class="now-media"><Headphones :size="15" />{{ nowMedia }}</span>
    </section>

    <PluginSlot name="overview" />

    <section class="stat-grid">
      <div class="stat">
        <span>{{ t("overview.stats.site") }}</span>
        <strong>{{ siteLabel }}</strong>
      </div>
      <div class="stat">
        <span>{{ t("overview.stats.device") }}</span>
        <strong>{{ config.device || none }}</strong>
      </div>
      <template v-if="reporterSupported">
        <div class="stat">
          <span>{{ t("overview.stats.heartbeat") }}</span>
          <strong>{{ formatCompactDateTime(reporterSnapshot.lastHeartbeatAt, locale, none) }}</strong>
        </div>
        <div class="stat">
          <span>{{ t("overview.stats.performance") }}</span>
          <strong>{{ performanceLabel }}</strong>
        </div>
      </template>
      <div v-else class="stat">
        <span>{{ t("overview.stats.connectivity") }}</span>
        <strong><span class="status" :data-tone="connectivity.tone">{{ connectivity.label }}</span></strong>
      </div>
    </section>

    <section v-if="reporterSupported" class="panel">
      <div class="panel-heading">
        <h3>{{ t("overview.recent") }}</h3>
        <Button
          v-if="recentLogs.length"
          :label="t('overview.allLogs')"
          severity="secondary"
          text
          size="small"
          @click="$emit('openLogs')"
        />
      </div>
      <ReporterLogList v-if="recentLogs.length" :logs="recentLogs" @open="$emit('openLogs')" />
      <p v-else class="muted-copy">{{ t("overview.noLogs") }}</p>
    </section>
  </div>
</template>
