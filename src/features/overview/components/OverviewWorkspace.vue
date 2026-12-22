<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import Button from "primevue/button";
import Message from "primevue/message";
import {
  Activity,
  Cpu,
  Globe,
  Headphones,
  HeartPulse,
  Laptop,
  Pause,
  Play,
  RefreshCw,
  ScrollText,
  Wifi,
} from "@lucide/vue";

import ReporterLogList from "@/features/realtime/components/ReporterLogList.vue";
import { validateConfig } from "@/lib/api";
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

const missingConfigTooltip = computed(() => {
  if (props.readiness) return "";
  const issues = validateConfig(props.config, props.capabilities);
  return issues.length ? issues.join("\n") : t("overview.setupRequired");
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
          <span
            v-else
            v-tooltip.bottom="{ value: missingConfigTooltip, disabled: readiness }"
            class="action-tooltip-wrap"
          >
            <Button
              :label="t('overview.start')"
              :loading="reporterBusy"
              :disabled="!readiness"
              @click="$emit('startReporter')"
            >
              <template #icon><Play :size="16" /></template>
            </Button>
          </span>
        </template>
        <span
          v-else
          v-tooltip.bottom="{ value: missingConfigTooltip, disabled: readiness }"
          class="action-tooltip-wrap"
        >
          <Button
            :label="t('overview.retry')"
            severity="secondary"
            :loading="mobileConnectivity.checking"
            :disabled="!readiness"
            @click="$emit('retryMobileConnectivity')"
          >
            <template #icon><RefreshCw :size="16" /></template>
          </Button>
        </span>
      </div>
    </header>

    <div class="message-stack">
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

    <div class="card-zone card-zone--stack">
      <section v-if="reporterSupported" class="ui-section now-card" :data-running="reporterSnapshot.running ? '' : undefined">
        <div class="card-header">
          <div class="card-title-group">
            <span class="card-icon card-icon--accent"><Activity :size="16" /></span>
            <h3>{{ t("overview.now.title") }}</h3>
          </div>
          <span class="status-pill" :data-tone="reporterSnapshot.running ? 'ok' : 'off'">
            {{ reporterSnapshot.running ? t("app.status.syncing") : t("app.status.paused") }}
          </span>
        </div>
        <div class="surface-group now">
          <strong>{{ nowTitle }}</strong>
          <span v-if="reporterSnapshot.running && nowView.subtitle">{{ nowView.subtitle }}</span>
          <span v-if="reporterSnapshot.running && nowMedia" class="now-media">
            <Headphones :size="15" />{{ nowMedia }}
          </span>
        </div>
      </section>

      <PluginSlot name="overview" />

      <section class="stat-flex-deck">
        <div class="surface-group stat-card">
          <div class="stat-card-head">
            <span class="stat-card-icon"><Globe :size="15" /></span>
            <span>{{ t("overview.stats.site") }}</span>
          </div>
          <strong>{{ siteLabel }}</strong>
        </div>
        <div class="surface-group stat-card">
          <div class="stat-card-head">
            <span class="stat-card-icon"><Laptop :size="15" /></span>
            <span>{{ t("overview.stats.device") }}</span>
          </div>
          <strong>{{ config.device || none }}</strong>
        </div>
        <template v-if="reporterSupported">
          <div class="surface-group stat-card">
            <div class="stat-card-head">
              <span class="stat-card-icon"><HeartPulse :size="15" /></span>
              <span>{{ t("overview.stats.heartbeat") }}</span>
            </div>
            <strong>{{ formatCompactDateTime(reporterSnapshot.lastHeartbeatAt, locale, none) }}</strong>
          </div>
          <div class="surface-group stat-card">
            <div class="stat-card-head">
              <span class="stat-card-icon"><Cpu :size="15" /></span>
              <span>{{ t("overview.stats.performance") }}</span>
            </div>
            <strong>{{ performanceLabel }}</strong>
          </div>
        </template>
        <div v-else class="surface-group stat-card">
          <div class="stat-card-head">
            <span class="stat-card-icon"><Wifi :size="15" /></span>
            <span>{{ t("overview.stats.connectivity") }}</span>
          </div>
          <strong><span class="status" :data-tone="connectivity.tone">{{ connectivity.label }}</span></strong>
        </div>
      </section>

      <section v-if="reporterSupported" class="ui-section panel">
        <div class="panel-heading">
          <div class="card-title-group">
            <span class="card-icon"><ScrollText :size="16" /></span>
            <h3>{{ t("overview.recent") }}</h3>
          </div>
          <Button
            v-if="recentLogs.length"
            :label="t('overview.allLogs')"
            severity="secondary"
            text
            size="small"
            @click="$emit('openLogs')"
          />
        </div>
        <div class="surface-group">
          <ReporterLogList v-if="recentLogs.length" :logs="recentLogs" @open="$emit('openLogs')" />
          <p v-else class="muted-copy">{{ t("overview.noLogs") }}</p>
        </div>
      </section>
    </div>
  </div>
</template>
