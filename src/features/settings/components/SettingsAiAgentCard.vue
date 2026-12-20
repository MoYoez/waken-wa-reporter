<script setup lang="ts">
import Button from "primevue/button";
import InputText from "primevue/inputtext";
import Message from "primevue/message";
import Select from "primevue/select";
import ToggleSwitch from "primevue/toggleswitch";
import { ChevronRight } from "@lucide/vue";
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";

import HelpTip from "@/app/components/HelpTip.vue";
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
    ["activeSources", status.activeSources.map((source) => t(`settings.aiAgent.sources.${source}`)).join(" + ") || "-"],
    ["bowlsStacked", status.bowlsStacked],
    ["magpieOnline", props.modelValue.enableMagpieProbe
      ? t(status.magpieOnline ? "settings.aiAgent.online" : "settings.aiAgent.offline")
      : "-"],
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
  <div class="setting-row">
    <div class="setting-copy">
      <div class="setting-name">
        <label for="ai-enabled">{{ t("settings.aiAgent.title") }}</label>
        <HelpTip :text="t('settings.aiAgent.description')" />
      </div>
    </div>
    <ToggleSwitch
      input-id="ai-enabled"
      :model-value="modelValue.enabled"
      @update:model-value="update('enabled', Boolean($event))"
    />
  </div>

  <div v-if="modelValue.enabled" class="setting-children">
    <div class="setting-row">
      <div class="setting-copy">
        <div class="setting-name">
          <label for="ai-override">{{ t("settings.aiAgent.override") }}</label>
          <HelpTip :text="t('settings.aiAgent.overrideHelp')" />
        </div>
      </div>
      <ToggleSwitch
        input-id="ai-override"
        :model-value="modelValue.overrideForegroundWhenActive"
        @update:model-value="update('overrideForegroundWhenActive', Boolean($event))"
      />
    </div>
    <div class="setting-row setting-row--field">
      <div class="setting-copy"><span>{{ t("settings.aiAgent.character") }}</span></div>
      <Select
        :model-value="modelValue.character"
        :options="characters"
        :aria-label="t('settings.aiAgent.character')"
        option-label="label"
        option-value="value"
        @update:model-value="update('character', $event)"
      />
    </div>
    <div class="setting-row setting-row--field">
      <div class="setting-copy"><span>{{ t("settings.aiAgent.granularity") }}</span></div>
      <Select
        :model-value="modelValue.tokenGranularity"
        :options="granularities"
        :aria-label="t('settings.aiAgent.granularity')"
        option-label="label"
        option-value="value"
        @update:model-value="update('tokenGranularity', $event)"
      />
    </div>
    <div class="setting-row setting-row--field">
      <div class="setting-copy">
        <div class="setting-name">
          <span>{{ t("settings.aiAgent.owner") }}</span>
          <HelpTip :text="t('settings.aiAgent.ownerHint')" />
        </div>
      </div>
      <InputText
        :model-value="modelValue.ownerLabel"
        :aria-label="t('settings.aiAgent.owner')"
        :placeholder="t('settings.aiAgent.ownerPlaceholder')"
        @update:model-value="update('ownerLabel', $event ?? '')"
      />
    </div>
    <div class="setting-row setting-row--field">
      <div class="setting-copy">
        <div class="setting-name">
          <span>{{ t("settings.aiAgent.window") }}</span>
          <HelpTip :text="t('settings.aiAgent.windowHelp')" />
        </div>
      </div>
      <InputText
        type="number" min="1" max="120"
        class="setting-number"
        :aria-label="t('settings.aiAgent.window')"
        :model-value="String(modelValue.activeWindowMinutes)"
        @update:model-value="update('activeWindowMinutes', Number($event))"
      />
    </div>
    <div class="setting-row">
      <div class="setting-copy">
        <div class="setting-name">
          <label for="ai-probe">{{ t("settings.aiAgent.probe") }}</label>
          <HelpTip :text="t('settings.aiAgent.probeHelp')" />
        </div>
      </div>
      <ToggleSwitch
        input-id="ai-probe"
        :model-value="modelValue.enableMagpieProbe"
        @update:model-value="update('enableMagpieProbe', Boolean($event))"
      />
    </div>
    <div v-if="modelValue.enableMagpieProbe" class="setting-row setting-row--field">
      <div class="setting-copy">
        <div class="setting-name">
          <span>{{ t("settings.aiAgent.port") }}</span>
          <HelpTip :text="t('settings.aiAgent.portHint')" />
        </div>
      </div>
      <InputText
        type="number" min="1" max="65535"
        class="setting-number"
        :aria-label="t('settings.aiAgent.port')"
        :model-value="String(modelValue.magpiePort)"
        @update:model-value="update('magpiePort', Number($event))"
      />
    </div>

    <details class="disclosure">
      <summary><ChevronRight :size="14" class="disclosure-icon" />{{ t("settings.aiAgent.paths") }}</summary>
      <div class="disclosure-body setting-list">
        <div v-for="path in paths" :key="path" class="setting-row setting-row--field">
          <div class="setting-copy"><span>{{ t(`settings.aiAgent.${path}`) }}</span></div>
          <InputText
            :model-value="modelValue[path]"
            :aria-label="t(`settings.aiAgent.${path}`)"
            :placeholder="t(path === 'whaleDataDir' ? 'settings.aiAgent.skip' : 'settings.aiAgent.detect')"
            @update:model-value="update(path, $event ?? '')"
          />
        </div>
      </div>
    </details>

    <div class="setting-row">
      <div class="setting-copy"><span>{{ t("settings.aiAgent.preview") }}</span></div>
      <Button
        :label="t('settings.aiAgent.refresh')"
        severity="secondary"
        size="small"
        :loading="loading"
        @click="refresh"
      />
    </div>
    <div v-if="preview" class="stat-grid ai-agent-preview" aria-live="polite">
      <div v-for="[key, value] in summary" :key="key" class="stat">
        <span>{{ t(`settings.aiAgent.${key}`) }}</span>
        <strong>{{ value }}</strong>
      </div>
    </div>
    <Message v-if="failed" severity="warn" :closable="false">{{ t("settings.aiAgent.failed") }}</Message>
  </div>
</template>
