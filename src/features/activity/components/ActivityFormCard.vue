<script setup lang="ts">
import { useI18n } from "vue-i18n";
import Button from "primevue/button";
import InputNumber from "primevue/inputnumber";
import InputText from "primevue/inputtext";
import Message from "primevue/message";
import ToggleSwitch from "primevue/toggleswitch";

import HelpTip from "@/app/components/HelpTip.vue";
import type { ActivityFormState } from "@/features/activity/composables/useActivityWorkspace";

defineProps<{
  form: ActivityFormState;
  mobileRuntime: boolean;
  hasConfigIssues: boolean;
  submitting: boolean;
}>();

defineEmits<{
  submit: [];
}>();

const { t } = useI18n();
</script>

<template>
  <section class="form-stack">
    <Message v-if="hasConfigIssues" severity="warn" :closable="false">
      {{ t("activity.settingsWarning") }}
    </Message>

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
      <Button
        :label="t('activity.submit')"
        :loading="submitting"
        @click="$emit('submit')"
      />
    </div>
  </section>
</template>
