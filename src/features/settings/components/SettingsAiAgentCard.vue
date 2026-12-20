<script setup lang="ts">
import Button from "primevue/button";
import Card from "primevue/card";
import InputText from "primevue/inputtext";
import Message from "primevue/message";
import Select from "primevue/select";
import Tag from "primevue/tag";
import ToggleSwitch from "primevue/toggleswitch";
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";

import { previewAiAgentStatus } from "@/lib/api";
import type { AiAgentBridgeConfig, AiAgentStatusPreview, ClientConfig } from "@/types";

const props = defineProps<{
  modelValue: AiAgentBridgeConfig;
  clientConfig: ClientConfig;
}>();
const emit = defineEmits<{
  "update:modelValue": [value: AiAgentBridgeConfig];
}>();

const { t, locale } = useI18n();
const showPaths = ref(false);
const loading = ref(false);
const failed = ref(false);
const preview = ref<AiAgentStatusPreview>();
const paths = ["whaleDataDir", "codexSessionsDir", "claudeProjectsDir"] as const;
const characters = computed(() =>
  ["auto", "whale", "claude", "gpt", "gemini", "kimi", "qwen", "grok", "glm"].map((value) => ({
    value, label: t(`settings.aiAgent.characters.${value}`),
  })),
);
const granularities = computed(() =>
  ["rounded-k", "bucket", "exact"].map((value) => ({
    value, label: t(`settings.aiAgent.granularities.${value}`),
  })),
);
const summary = computed(() => {
  const status = preview.value;
  if (!status) return [];
  return [
    ["processName", status.processName],
    ["processTitle", status.processTitle],
    ["mood", t(`settings.aiAgent.moods.${status.mood}`)],
    ["activeSources", status.activeSources.map((source) => t(`settings.aiAgent.sources.${source}`)).join(" + ") || t("settings.notify.none")],
    ["bowlsStacked", status.bowlsStacked],
    ["magpieOnline", props.modelValue.enableMagpieProbe
      ? t(status.magpieOnline ? "settings.aiAgent.online" : "settings.aiAgent.offline")
      : t("settings.tags.disabled")],
  ];
});

function update<Key extends keyof AiAgentBridgeConfig>(key: Key, value: AiAgentBridgeConfig[Key]) {
  emit("update:modelValue", { ...props.modelValue, [key]: value });
}

let revision = 0;
watch([() => props.modelValue, locale], () => {
  revision++;
  preview.value = undefined;
  failed.value = false;
});

async function refresh() {
  const requested = revision;
  loading.value = true;
  failed.value = false;
  preview.value = undefined;
  try {
    const result = await previewAiAgentStatus(props.clientConfig);
    if (requested !== revision) return;
    if (result.success && result.data) {
      preview.value = result.data;
    } else {
      failed.value = true;
    }
  } catch {
    failed.value = requested === revision;
  } finally {
    loading.value = false;
  }
}
</script>

<template>
  <Card class="glass-card">
    <template #title>
      <div class="panel-heading">
        <h3>{{ t("settings.aiAgent.title") }}</h3>
        <Tag
          :value="t(modelValue.enabled ? 'settings.tags.enabled' : 'settings.tags.disabled')"
          :severity="modelValue.enabled ? 'success' : 'secondary'"
          rounded
        />
      </div>
    </template>
    <template #content>
      <div class="panel-grid">
        <div class="reporter-enabled-card field-span-2">
          <div class="reporter-enabled-copy">
            <label class="field-label" for="ai-enabled">{{ t("settings.aiAgent.enable") }}</label>
            <span>{{ t("settings.aiAgent.description") }}</span>
          </div>
          <ToggleSwitch
            input-id="ai-enabled"
            :model-value="modelValue.enabled"
            @update:model-value="update('enabled', Boolean($event))"
          />
        </div>
        <template v-if="modelValue.enabled">
          <div class="reporter-enabled-card field-span-2">
            <label class="field-label" for="ai-override">{{ t("settings.aiAgent.override") }}</label>
            <ToggleSwitch
              input-id="ai-override"
              :model-value="modelValue.overrideForegroundWhenActive"
              @update:model-value="update('overrideForegroundWhenActive', Boolean($event))"
            />
          </div>
          <label class="field-block">
            <span class="field-label">{{ t("settings.aiAgent.character") }}</span>
            <Select
              :model-value="modelValue.character"
              :options="characters"
              option-label="label"
              option-value="value"
              @update:model-value="update('character', $event)"
            />
          </label>
          <label class="field-block">
            <span class="field-label">{{ t("settings.aiAgent.granularity") }}</span>
            <Select
              :model-value="modelValue.tokenGranularity"
              :options="granularities"
              option-label="label"
              option-value="value"
              @update:model-value="update('tokenGranularity', $event)"
            />
          </label>
          <label class="field-block">
            <span class="field-label">{{ t("settings.aiAgent.owner") }}</span>
            <InputText
              :model-value="modelValue.ownerLabel"
              :placeholder="t('settings.aiAgent.ownerPlaceholder')"
              @update:model-value="update('ownerLabel', $event ?? '')"
            />
          </label>
          <label class="field-block">
            <span class="field-label">{{ t("settings.aiAgent.window") }}</span>
            <InputText
              type="number" min="1" max="120"
              :model-value="String(modelValue.activeWindowMinutes)"
              @update:model-value="update('activeWindowMinutes', Number($event))"
            />
          </label>
          <div class="reporter-enabled-card">
            <label class="field-label" for="ai-probe">{{ t("settings.aiAgent.probe") }}</label>
            <ToggleSwitch
              input-id="ai-probe"
              :model-value="modelValue.enableMagpieProbe"
              @update:model-value="update('enableMagpieProbe', Boolean($event))"
            />
          </div>
          <label class="field-block">
            <span class="field-label">{{ t("settings.aiAgent.port") }}</span>
            <InputText
              type="number" min="1" max="65535"
              :disabled="!modelValue.enableMagpieProbe"
              :model-value="String(modelValue.magpiePort)"
              @update:model-value="update('magpiePort', Number($event))"
            />
            <small class="field-help">{{ t("settings.aiAgent.portHint") }}</small>
          </label>
          <div class="advanced-timings-card field-span-2">
            <button
              type="button"
              class="advanced-toggle-button"
              :aria-expanded="showPaths"
              @click="showPaths = !showPaths"
            >
              <i :class="showPaths ? 'pi pi-chevron-up' : 'pi pi-chevron-down'" />
              <span>{{ t("settings.aiAgent.paths") }}</span>
            </button>
            <div v-if="showPaths" class="advanced-timings-content advanced-timings-content--expanded">
              <label v-for="path in paths" :key="path" class="field-block">
                <span class="field-label">{{ t(`settings.aiAgent.${path}`) }}</span>
                <InputText
                  :model-value="modelValue[path]"
                  :placeholder="t(path === 'whaleDataDir' ? 'settings.aiAgent.skip' : 'settings.aiAgent.detect')"
                  @update:model-value="update(path, $event ?? '')"
                />
              </label>
            </div>
          </div>
        </template>
      </div>
      <template v-if="modelValue.enabled">
        <div class="actions-row discord-presence-actions">
          <Button
            :label="t('settings.aiAgent.refresh')"
            icon="pi pi-refresh"
            :loading="loading"
            @click="refresh"
          />
        </div>
        <div v-if="preview" class="overview-summary discord-presence-summary" aria-live="polite">
          <div v-for="[key, value] in summary" :key="key" class="overview-item">
            <span>{{ t(`settings.aiAgent.${key}`) }}</span>
            <strong>{{ value }}</strong>
          </div>
        </div>
        <div class="message-stack">
          <Message v-if="failed" severity="warn" :closable="false">
            {{ t("settings.aiAgent.failed") }}
          </Message>
          <Message severity="secondary" :closable="false">
            {{ t("settings.aiAgent.privacy") }}
          </Message>
        </div>
      </template>
    </template>
  </Card>
</template>
