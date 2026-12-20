<script setup lang="ts">
import Button from "primevue/button";
import { useI18n } from "vue-i18n";

const emit = defineEmits<{
  apply: [];
  revert: [];
}>();

const { t } = useI18n();
</script>

<template>
  <section class="pending-save-float" aria-live="polite">
    <span>{{ t("app.pendingSave.title") }}</span>
    <div class="pending-save-float-actions">
      <Button
        :label="t('app.pendingSave.revert')"
        severity="secondary"
        text
        size="small"
        @click="emit('revert')"
      />
      <Button
        :label="t('app.pendingSave.apply')"
        size="small"
        @click="emit('apply')"
      />
    </div>
  </section>
</template>
