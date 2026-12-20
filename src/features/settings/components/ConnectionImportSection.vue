<script setup lang="ts">
import { onBeforeUnmount, toRefs, watch } from "vue";
import Button from "primevue/button";
import Textarea from "primevue/textarea";
import { Camera, X } from "@lucide/vue";
import { useI18n } from "vue-i18n";

const text = defineModel<string>("text", { required: true });

const props = defineProps<{
  canScanQr?: boolean;
  scanQrLoading?: boolean;
}>();

const { canScanQr, scanQrLoading } = toRefs(props);

const emit = defineEmits<{
  import: [];
  scanQr: [];
  cancelScanQr: [];
}>();

const { t } = useI18n();

function setScanMode(active: boolean) {
  document.documentElement.classList.toggle("qr-scan-active", active);
}

watch(
  scanQrLoading,
  (active) => {
    setScanMode(Boolean(active));
  },
  { immediate: true },
);

onBeforeUnmount(() => {
  setScanMode(false);
});
</script>

<template>
  <div class="form-stack">
    <Textarea
      v-model="text"
      rows="3"
      auto-resize
      :aria-label="t('connectionPanel.placeholders.importConfig')"
      :placeholder="t('connectionPanel.placeholders.importConfig')"
    />
    <div class="actions-row">
      <Button
        v-if="canScanQr"
        :label="t('connectionPanel.buttons.scanQr')"
        severity="secondary"
        text
        size="small"
        :loading="scanQrLoading"
        @click="emit('scanQr')"
      >
        <template #icon><Camera :size="16" /></template>
      </Button>
      <Button
        :label="t('connectionPanel.buttons.import')"
        severity="secondary"
        size="small"
        :disabled="scanQrLoading || !text.trim()"
        @click="emit('import')"
      />
    </div>
    <Teleport to="body">
      <div v-if="scanQrLoading" class="qr-scan-overlay" role="status" aria-live="polite">
        <div class="qr-scan-frame" aria-hidden="true">
          <span />
        </div>
        <div class="qr-scan-copy">
          <strong>{{ t("connectionPanel.qrScan.title") }}</strong>
          <span>{{ t("connectionPanel.qrScan.detail") }}</span>
        </div>
        <Button
          :label="t('connectionPanel.buttons.cancelScan')"
          severity="secondary"
          @click="emit('cancelScanQr')"
        >
          <template #icon><X :size="16" /></template>
        </Button>
      </div>
    </Teleport>
  </div>
</template>
