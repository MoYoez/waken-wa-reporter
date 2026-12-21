<script setup lang="ts">
import Button from "primevue/button";
import { useI18n } from "vue-i18n";

import HelpTip from "@/app/components/HelpTip.vue";

defineProps<{
  userCode: string | null;
  starting: boolean;
}>();

const emit = defineEmits<{
  start: [];
  cancel: [];
}>();

const { t } = useI18n();
</script>

<template>
  <div class="setting-row">
    <div class="setting-copy">
      <div class="setting-name">
        <span>{{ t("connectionPanel.authorize.title") }}</span>
        <HelpTip :text="t('connectionPanel.authorize.help')" />
      </div>
    </div>
    <Button
      v-if="!userCode"
      :label="t('connectionPanel.authorize.start')"
      size="small"
      :loading="starting"
      @click="emit('start')"
    />
    <Button
      v-else
      :label="t('connectionPanel.authorize.cancel')"
      severity="secondary"
      text
      size="small"
      @click="emit('cancel')"
    />
  </div>
  <div v-if="userCode" class="authorize-code" role="status">
    <span class="authorize-code-label">{{ t("connectionPanel.authorize.codeLabel") }}</span>
    <strong class="authorize-code-value">{{ userCode }}</strong>
    <span class="authorize-code-label">{{ t("connectionPanel.authorize.waiting") }}</span>
  </div>
</template>

<style scoped>
.authorize-code {
  display: grid;
  gap: 4px;
  padding: 12px 14px;
  border-radius: var(--radius);
  background: var(--well);
}

.authorize-code-label {
  font-size: 12px;
  color: var(--ink-muted);
}

.authorize-code-value {
  font-family: var(--mono);
  font-size: 20px;
  letter-spacing: 0.2em;
  color: var(--ink-strong);
}
</style>
