<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import Button from "primevue/button";
import InputNumber from "primevue/inputnumber";
import InputText from "primevue/inputtext";
import ToggleSwitch from "primevue/toggleswitch";
import { Send } from "@lucide/vue";

import HelpTip from "@/app/components/HelpTip.vue";
import type { ActivityFormState } from "@/features/activity/composables/useActivityWorkspace";

const props = defineProps<{
  form: ActivityFormState;
  mobileRuntime: boolean;
  configIssues: string[];
  hasConfigIssues: boolean;
  submitting: boolean;
}>();

defineEmits<{
  submit: [];
}>();

const { t } = useI18n();

const configIssuesTooltip = computed(() =>
  props.configIssues.length ? props.configIssues.join("\n") : t("activity.settingsWarning"),
);
</script>

<template>
  <section class="ui-section panel">
    <header class="box-card-header">
      <div class="box-card-title">
        <span class="box-card-icon"><Send :size="18" /></span>
        <h2>{{ t("app.sections.activity.title") }}</h2>
      </div>
    </header>

    <div class="surface-group surface-group--box form-stack">
      <label class="field-block">
        <span class="field-label">{{ t("activity.fields.name") }}</span>
        <InputText v-model="form.processName" :placeholder="t('activity.placeholders.name')" />
      </label>

      <label class="field-block">
        <span class="field-label">{{ t("activity.fields.title") }}</span>
        <InputText v-model="form.processTitle" :placeholder="t('activity.placeholders.title')" />
      </label>

      <div class="setting-list">
        <div class="setting-row">
          <div class="setting-copy">
            <div class="setting-name">
              <label for="manual-persist-minutes">{{ t("activity.fields.persistMinutes") }}</label>
              <HelpTip :text="t('activity.help.persistMinutes')" />
            </div>
          </div>
          <InputNumber
            v-model="form.persistMinutes"
            input-id="manual-persist-minutes"
            :min="1"
            :max="1440"
            :suffix="t('activity.minutesSuffix')"
            class="setting-number"
          />
        </div>
        <div v-if="!mobileRuntime" class="setting-row">
          <div class="setting-copy">
            <div class="setting-name">
              <label for="manual-include-battery">{{ t("activity.fields.includeBattery") }}</label>
              <HelpTip :text="t('activity.help.includeBattery')" />
            </div>
          </div>
          <ToggleSwitch v-model="form.includeBattery" input-id="manual-include-battery" />
        </div>
      </div>

      <div class="actions-row">
        <span
          v-tooltip.top="{ value: configIssuesTooltip, disabled: !hasConfigIssues }"
          class="action-tooltip-wrap"
        >
          <Button
            :label="t('activity.submit')"
            :loading="submitting"
            :disabled="hasConfigIssues"
            @click="$emit('submit')"
          />
        </span>
      </div>
    </div>
  </section>
</template>
