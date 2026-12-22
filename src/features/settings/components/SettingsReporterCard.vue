<script setup lang="ts">
import { computed, ref, watch } from "vue";
import Button from "primevue/button";
import InputText from "primevue/inputtext";
import Select from "primevue/select";
import ToggleSwitch from "primevue/toggleswitch";
import { Activity } from "@lucide/vue";
import { useI18n } from "vue-i18n";

import HelpTip from "@/app/components/HelpTip.vue";
import type {
  SelfTestCardView,
  SelfTestPermissionAction,
} from "@/features/settings/composables/settingsWorkspaceProbeText";
import {
  formatReporterTimingIssueBrief,
  HEARTBEAT_SOFT_CEILING_MS,
  validateReporterTimingInput,
} from "@/lib/reporterTimingValidation";
import {
  PERFORMANCE_PRESETS,
  type ClientConfig,
  type NeteaseMediaSource,
  type PerformanceMode,
} from "@/types";

type ReportContentKey =
  | "reportForegroundApp"
  | "reportWindowTitle"
  | "reportMedia"
  | "reportPlaySource"
  | "reportMediaArtwork"
  | "reportPlaybackAppIcon"
  | "reportMediaGenre";

const REPORT_CONTENT_KEYS: ReportContentKey[] = [
  "reportForegroundApp",
  "reportWindowTitle",
  "reportMedia",
  "reportPlaySource",
  "reportMediaArtwork",
  "reportPlaybackAppIcon",
  "reportMediaGenre",
];
const PERFORMANCE_MODES: PerformanceMode[] = ["realtime", "balanced", "powersave", "custom"];
const NETEASE_MEDIA_SOURCES: NeteaseMediaSource[] = ["system", "native", "inflink"];

const props = defineProps<{
  modelValue: ClientConfig;
  neteaseMediaSourceSupported: boolean;
  selfTestSupported: boolean;
  selfTestLoading: boolean;
  accessibilityPermissionLoading: boolean;
  selfTestCards: SelfTestCardView[];
  selfTestHintKey: string;
}>();

const emit = defineEmits<{
  updateFields: [patch: Partial<ClientConfig>];
  selfTest: [];
  requestPermission: [action: SelfTestPermissionAction];
}>();

const { t } = useI18n();

const performanceOptions = computed(() =>
  PERFORMANCE_MODES.map((value) => ({
    value,
    label: t(`connectionPanel.performance.options.${value}`),
  })),
);
const neteaseMediaSources = computed(() =>
  NETEASE_MEDIA_SOURCES.map((value) => ({
    value,
    label: t(`connectionPanel.neteaseMediaSource.options.${value}`),
  })),
);

const pollIntervalInput = ref(String(props.modelValue.pollIntervalMs));
const heartbeatIntervalInput = ref(String(props.modelValue.heartbeatIntervalMs));
const pollIntervalIssue = computed(() =>
  validateReporterTimingInput("pollIntervalMs", pollIntervalInput.value, props.modelValue.pollIntervalMs).issue,
);
const heartbeatIntervalIssue = computed(() =>
  validateReporterTimingInput("heartbeatIntervalMs", heartbeatIntervalInput.value, props.modelValue.heartbeatIntervalMs).issue,
);
const heartbeatAboveCeiling = computed(
  () => props.modelValue.heartbeatIntervalMs > HEARTBEAT_SOFT_CEILING_MS,
);

watch(
  () => props.modelValue.pollIntervalMs,
  (value) => {
    if (!pollIntervalIssue.value) pollIntervalInput.value = String(value);
  },
);
watch(
  () => props.modelValue.heartbeatIntervalMs,
  (value) => {
    if (!heartbeatIntervalIssue.value) heartbeatIntervalInput.value = String(value);
  },
);

function updateField<K extends keyof ClientConfig>(key: K, value: ClientConfig[K]) {
  emit("updateFields", { [key]: value } as Partial<ClientConfig>);
}

function applyPerformanceMode(mode: PerformanceMode) {
  if (mode === "custom") {
    updateField("performanceMode", mode);
    return;
  }
  emit("updateFields", { ...PERFORMANCE_PRESETS[mode], performanceMode: mode });
}

function updateTimingField(key: "pollIntervalMs" | "heartbeatIntervalMs", input: string | undefined) {
  const raw = input ?? "";
  if (key === "pollIntervalMs") {
    pollIntervalInput.value = raw;
  } else {
    heartbeatIntervalInput.value = raw;
  }
  const result = validateReporterTimingInput(key, raw, props.modelValue[key]);
  if (result.value !== undefined) {
    updateField(key, result.value);
  }
}

function permissionActionLabel(action: SelfTestPermissionAction) {
  if (action === "usage") return t("settings.reporter.usageAccess");
  if (action === "notification") return t("settings.reporter.notificationAccess");
  return t("settings.reporter.accessibility");
}
</script>

<template>
  <section class="ui-section panel">
    <div class="panel-heading">
      <div class="card-title-group">
        <span class="card-icon card-icon--accent"><Activity :size="16" /></span>
        <h3>{{ t("settings.reporter.title") }}</h3>
      </div>
    </div>

    <div class="surface-group surface-group--stack">
      <div class="setting-list">
        <div class="setting-row">
          <div class="setting-copy">
            <div class="setting-name">
              <label for="settings-reporter-enabled">{{ t("connectionPanel.fields.reporterEnabled") }}</label>
              <HelpTip :text="t('connectionPanel.help.reporterEnabled')" />
            </div>
          </div>
          <ToggleSwitch
            :model-value="modelValue.reporterEnabled"
            input-id="settings-reporter-enabled"
            @update:model-value="updateField('reporterEnabled', Boolean($event))"
          />
        </div>

        <div class="setting-row setting-row--field">
          <div class="setting-copy">
            <div class="setting-name">
              <span>{{ t("connectionPanel.performance.label") }}</span>
              <HelpTip :text="t('connectionPanel.help.performance')" />
            </div>
          </div>
          <Select
            :model-value="modelValue.performanceMode"
            :options="performanceOptions"
            :aria-label="t('connectionPanel.performance.label')"
            option-label="label"
            option-value="value"
            @update:model-value="applyPerformanceMode($event as PerformanceMode)"
          />
        </div>

        <template v-if="modelValue.performanceMode === 'custom'">
          <div class="setting-row setting-row--field">
            <div class="setting-copy"><span>{{ t("connectionPanel.fields.pollInterval") }} (ms)</span></div>
            <div class="setting-control">
              <InputText
                :model-value="pollIntervalInput"
                :invalid="Boolean(pollIntervalIssue)"
                :aria-label="t('connectionPanel.fields.pollInterval')"
                :placeholder="t('connectionPanel.placeholders.pollInterval')"
                @update:model-value="updateTimingField('pollIntervalMs', $event)"
              />
              <small v-if="pollIntervalIssue" class="field-help field-help-error">
                {{ formatReporterTimingIssueBrief(pollIntervalIssue, t) }}
              </small>
            </div>
          </div>
          <div class="setting-row setting-row--field">
            <div class="setting-copy"><span>{{ t("connectionPanel.fields.heartbeatInterval") }} (ms)</span></div>
            <div class="setting-control">
              <InputText
                :model-value="heartbeatIntervalInput"
                :invalid="Boolean(heartbeatIntervalIssue)"
                :aria-label="t('connectionPanel.fields.heartbeatInterval')"
                :placeholder="t('connectionPanel.placeholders.heartbeatInterval')"
                @update:model-value="updateTimingField('heartbeatIntervalMs', $event)"
              />
              <small v-if="heartbeatIntervalIssue" class="field-help field-help-error">
                {{ formatReporterTimingIssueBrief(heartbeatIntervalIssue, t) }}
              </small>
              <small v-else-if="heartbeatAboveCeiling" class="field-help field-help-error">
                {{ t("connectionPanel.performance.heartbeatCeilingHint", { ceiling: HEARTBEAT_SOFT_CEILING_MS / 1000 }) }}
              </small>
            </div>
          </div>
        </template>

        <div v-if="neteaseMediaSourceSupported" class="setting-row setting-row--field">
          <div class="setting-copy">
            <div class="setting-name">
              <span>{{ t("connectionPanel.neteaseMediaSource.label") }}</span>
              <HelpTip :text="t('connectionPanel.help.neteaseMediaSource')" />
            </div>
          </div>
          <Select
            :model-value="modelValue.neteaseMediaSource"
            :options="neteaseMediaSources"
            :disabled="!modelValue.reportMedia"
            :aria-label="t('connectionPanel.neteaseMediaSource.label')"
            option-label="label"
            option-value="value"
            @update:model-value="updateField('neteaseMediaSource', $event as NeteaseMediaSource)"
          />
        </div>
      </div>

      <div class="sub-group-block">
        <h4 class="panel-subhead">{{ t("connectionPanel.sections.reportContent") }}</h4>
        <div class="toggle-grid">
          <div v-for="key in REPORT_CONTENT_KEYS" :key="key" class="setting-row">
            <div class="setting-copy">
              <div class="setting-name">
                <label :for="`settings-${key}`">{{ t(`connectionPanel.reportContent.${key}`) }}</label>
                <HelpTip :text="t(`connectionPanel.reportContentHelp.${key}`)" />
              </div>
            </div>
            <ToggleSwitch
              :model-value="modelValue[key]"
              :input-id="`settings-${key}`"
              @update:model-value="updateField(key, Boolean($event))"
            />
          </div>
        </div>
      </div>

      <template v-if="selfTestSupported">
        <div class="setting-list">
          <div class="setting-row">
            <div class="setting-copy">
              <div class="setting-name">
                <span>{{ t("settings.selfTest.title") }}</span>
                <HelpTip :text="t('settings.selfTest.help')" />
              </div>
            </div>
            <Button
              :label="t('settings.selfTest.run')"
              severity="secondary"
              size="small"
              :loading="selfTestLoading"
              @click="emit('selfTest')"
            />
          </div>
        </div>

        <div v-if="selfTestCards.length" class="self-test-list">
          <div v-for="card in selfTestCards" :key="card.key" class="self-test-item">
            <div class="self-test-head">
              <span class="status" :data-tone="card.success ? 'ok' : 'bad'">{{ t(card.titleKey) }}</span>
              <Button
                v-if="card.permissionAction"
                :label="permissionActionLabel(card.permissionAction)"
                severity="secondary"
                text
                size="small"
                :loading="accessibilityPermissionLoading"
                @click="emit('requestPermission', card.permissionAction)"
              />
            </div>
            <p>{{ card.primaryText }}</p>
            <p v-if="card.secondaryText">{{ card.secondaryText }}</p>
          </div>
          <p v-if="selfTestHintKey" class="field-help">{{ t(selfTestHintKey) }}</p>
        </div>
      </template>
    </div>
  </section>
</template>
