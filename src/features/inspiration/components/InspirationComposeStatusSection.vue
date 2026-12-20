<script setup lang="ts">
import Button from "primevue/button";
import InputText from "primevue/inputtext";
import Message from "primevue/message";
import Select from "primevue/select";
import ToggleSwitch from "primevue/toggleswitch";
import { RefreshCw } from "@lucide/vue";
import { useI18n } from "vue-i18n";

import HelpTip from "@/app/components/HelpTip.vue";
import type { ActivitySelectOption } from "@/features/inspiration/types";

const attachCurrentStatus = defineModel<boolean>("attachCurrentStatus", { required: true });
const attachStatusIncludeDeviceInfo = defineModel<boolean>("attachStatusIncludeDeviceInfo", {
  required: true,
});
const statusSnapshotInput = defineModel<string>("statusSnapshotInput", { required: true });
const statusSnapshotDeviceName = defineModel<string>("statusSnapshotDeviceName", { required: true });
const selectedActivityKey = defineModel<string>("selectedActivityKey", { required: true });

defineProps<{
  mobileRuntime: boolean;
  activityOptions: ActivitySelectOption[];
  activityLoading: boolean;
  selectedSnapshotPreview: string;
  activityLoadError: string;
}>();

const emit = defineEmits<{
  refreshActivities: [];
}>();

const { t } = useI18n();
</script>

<template>
  <div class="setting-list">
    <div class="setting-row">
      <div class="setting-copy">
        <div class="setting-name">
          <label for="attach-current-status">{{ t("inspiration.toggles.attachStatus") }}</label>
          <HelpTip :text="t('inspiration.help.attachStatus')" />
        </div>
      </div>
      <ToggleSwitch v-model="attachCurrentStatus" input-id="attach-current-status" />
    </div>

    <template v-if="attachCurrentStatus">
      <div class="setting-row">
        <div class="setting-copy">
          <div class="setting-name">
            <label for="attach-device-info">{{ t("inspiration.toggles.attachDeviceInfo") }}</label>
            <HelpTip :text="t('inspiration.help.attachDeviceInfo')" />
          </div>
        </div>
        <ToggleSwitch v-model="attachStatusIncludeDeviceInfo" input-id="attach-device-info" />
      </div>

      <div v-if="mobileRuntime" class="form-stack">
        <InputText
          v-model="statusSnapshotInput"
          :aria-label="t('inspiration.placeholders.statusInput')"
          :placeholder="t('inspiration.placeholders.statusInput')"
        />
        <InputText
          v-model="statusSnapshotDeviceName"
          :aria-label="t('inspiration.placeholders.deviceName')"
          :placeholder="t('inspiration.placeholders.deviceName')"
        />
      </div>
      <div v-else class="activity-select-row">
        <Select
          v-model="selectedActivityKey"
          class="activity-select"
          :options="activityOptions"
          option-label="label"
          option-value="value"
          show-clear
          filter
          :loading="activityLoading"
          :placeholder="t('inspiration.placeholders.activitySelect')"
        />
        <Button
          v-tooltip.top="t('inspiration.buttons.refreshActivities')"
          severity="secondary"
          text
          :loading="activityLoading"
          :aria-label="t('inspiration.buttons.refreshActivities')"
          @click="emit('refreshActivities')"
        >
          <template #icon><RefreshCw :size="16" /></template>
        </Button>
      </div>
      <Message v-if="activityLoadError" severity="warn" :closable="false">{{ activityLoadError }}</Message>
      <p v-if="selectedSnapshotPreview" class="snapshot-preview">{{ selectedSnapshotPreview }}</p>
    </template>
  </div>
</template>
