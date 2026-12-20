<script setup lang="ts">
import Button from "primevue/button";
import Dialog from "primevue/dialog";
import { useI18n } from "vue-i18n";

defineProps<{
  visible: boolean;
  message?: string | null;
  approvalUrl?: string | null;
}>();

const emit = defineEmits<{
  close: [];
}>();

const { t } = useI18n();
</script>

<template>
  <Dialog
    :visible="visible"
    modal
    dismissable-mask
    :draggable="false"
    :header="t('app.pendingApproval.header')"
    style="width: min(480px, calc(100vw - 24px))"
    @update:visible="(nextVisible) => !nextVisible && emit('close')"
  >
    <div class="form-stack">
      <p class="muted-copy">{{ message || t("app.pendingApproval.defaultMessage") }}</p>
      <div v-if="approvalUrl" class="note-block">
        <small>{{ t("app.pendingApproval.approvalUrl") }}</small>
        <span class="setting-value--mono">{{ approvalUrl }}</span>
      </div>
      <div class="actions-row">
        <Button :label="t('app.pendingApproval.confirm')" @click="emit('close')" />
      </div>
    </div>
  </Dialog>
</template>
