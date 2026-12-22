<script setup lang="ts">
import Button from "primevue/button";
import InputNumber from "primevue/inputnumber";
import InputText from "primevue/inputtext";
import Select from "primevue/select";
import ToggleSwitch from "primevue/toggleswitch";
import { ArrowLeft, Puzzle, SlidersHorizontal, Sparkles } from "@lucide/vue";
import { useI18n } from "vue-i18n";

import HelpTip from "@/app/components/HelpTip.vue";
import PluginSlot from "@/plugins/PluginSlot.vue";
import { localize, registry } from "@/plugins/runtime";
import type { PluginInfo, PluginSettingSpec } from "@/types";

const props = defineProps<{
  plugin: PluginInfo;
  draft: Record<string, unknown>;
  busy: boolean;
}>();

const emit = defineEmits<{
  back: [];
  toggle: [enabled: boolean];
  uninstall: [];
  saveSetting: [key: string, value: unknown];
}>();

const { t } = useI18n();

function optionsOf(spec: PluginSettingSpec) {
  return (spec.options ?? []).map((option) => ({
    value: option.value,
    label: localize(option.label),
  }));
}

function permissionLabels(plugin: PluginInfo) {
  return plugin.permissions
    .map((permission) => t(`settings.plugins.permissions.${permission}.label`))
    .join(t("settings.plugins.listSeparator"));
}

function updateDraft(key: string, value: unknown) {
  props.draft[key] = value;
  emit("saveSetting", key, value);
}
</script>

<template>
  <div class="workspace-grid">
    <header class="page-header">
      <div class="plugin-detail-heading">
        <Button
          severity="secondary"
          text
          size="small"
          :label="t('settings.plugins.backToList')"
          @click="emit('back')"
        >
          <template #icon><ArrowLeft :size="15" /></template>
        </Button>
        <h2>{{ localize(plugin.name) }}</h2>
      </div>
      <div class="page-actions">
        <Button
          :label="t('settings.plugins.uninstall')"
          severity="secondary"
          text
          size="small"
          :disabled="busy"
          @click="emit('uninstall')"
        />
        <ToggleSwitch
          :model-value="plugin.enabled"
          :input-id="`plugin-detail-${plugin.id}`"
          :disabled="busy || !plugin.version"
          @update:model-value="emit('toggle', Boolean($event))"
        />
      </div>
    </header>

    <div class="card-zone">
      <section class="ui-section panel">
        <div class="panel-heading">
          <div class="card-title-group">
            <span class="card-icon card-icon--accent"><Puzzle :size="16" /></span>
            <h3>{{ localize(plugin.name) }}</h3>
          </div>
          <div class="plugin-card-tags plugin-card-tags--inline">
            <small v-if="plugin.version" class="plugin-tag plugin-tag--version">v{{ plugin.version }}</small>
            <small class="plugin-tag plugin-tag--id">{{ plugin.id }}</small>
            <small v-if="plugin.forceRewrite" class="plugin-tag plugin-tag--accent">{{ t("settings.plugins.forceRewrite") }}</small>
            <small v-if="plugin.siteCss" class="plugin-tag plugin-tag--permission">{{ t("settings.plugins.siteCss") }}</small>
          </div>
        </div>
        <div class="surface-group plugin-detail-summary">
          <p v-if="plugin.description" class="plugin-detail-desc">{{ localize(plugin.description) }}</p>
          <div v-if="plugin.permissions.length" class="plugin-card-tags">
            <small class="plugin-tag plugin-tag--permission">{{ permissionLabels(plugin) }}</small>
          </div>
          <small v-if="plugin.error" class="field-help-error">{{ plugin.error }}</small>
          <small v-if="registry.errors[plugin.id]" class="field-help-error">{{ registry.errors[plugin.id] }}</small>
        </div>
      </section>

      <div class="card-flex-row card-flex-row--split">
        <section v-if="plugin.settings.length" class="ui-section panel card-slot card-slot--main">
          <div class="panel-heading">
            <div class="card-title-group">
              <span class="card-icon card-icon--accent"><SlidersHorizontal :size="16" /></span>
              <h3>{{ t("settings.plugins.settings") }}</h3>
            </div>
          </div>
          <div class="surface-group setting-list">
            <div
              v-for="spec in plugin.settings"
              :key="spec.key"
              class="setting-row"
              :class="{ 'setting-row--field': spec.type === 'text' || spec.type === 'select' }"
            >
              <div class="setting-copy">
                <div class="setting-name">
                  <label :for="`plugin-${plugin.id}-${spec.key}`">{{ localize(spec.label) }}</label>
                  <HelpTip v-if="spec.help" :text="localize(spec.help)" />
                </div>
              </div>
              <ToggleSwitch
                v-if="spec.type === 'toggle'"
                :model-value="Boolean(draft[spec.key])"
                :input-id="`plugin-${plugin.id}-${spec.key}`"
                :disabled="busy"
                @update:model-value="updateDraft(spec.key, Boolean($event))"
              />
              <Select
                v-else-if="spec.type === 'select'"
                :model-value="draft[spec.key]"
                :options="optionsOf(spec)"
                option-label="label"
                option-value="value"
                :input-id="`plugin-${plugin.id}-${spec.key}`"
                :disabled="busy"
                @update:model-value="updateDraft(spec.key, $event)"
              />
              <InputNumber
                v-else-if="spec.type === 'number'"
                :model-value="draft[spec.key] as number"
                class="setting-number"
                :use-grouping="false"
                :input-id="`plugin-${plugin.id}-${spec.key}`"
                :disabled="busy"
                @update:model-value="draft[spec.key] = $event"
                @blur="emit('saveSetting', spec.key, draft[spec.key])"
              />
              <InputText
                v-else
                :model-value="draft[spec.key] as string"
                :id="`plugin-${plugin.id}-${spec.key}`"
                :disabled="busy"
                @update:model-value="draft[spec.key] = $event ?? ''"
                @change="emit('saveSetting', spec.key, draft[spec.key])"
              />
            </div>
          </div>
        </section>

        <section v-if="plugin.ui?.script" class="ui-section panel card-slot card-slot--side">
          <div class="panel-heading">
            <div class="card-title-group">
              <span class="card-icon"><Sparkles :size="16" /></span>
              <h3>{{ t("settings.plugins.livePanel") }}</h3>
            </div>
          </div>
          <div class="surface-group">
            <PluginSlot name="plugin-settings" :plugin-id="plugin.id" />
          </div>
        </section>
      </div>
    </div>
  </div>
</template>
