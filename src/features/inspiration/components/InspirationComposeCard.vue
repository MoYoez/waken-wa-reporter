<script setup lang="ts">
import { Sparkles } from "@lucide/vue";
import { useI18n } from "vue-i18n";

import InspirationComposeAssetsSection from "@/features/inspiration/components/InspirationComposeAssetsSection.vue";
import InspirationComposeBodySection from "@/features/inspiration/components/InspirationComposeBodySection.vue";
import InspirationComposeStatusSection from "@/features/inspiration/components/InspirationComposeStatusSection.vue";
import type {
  ActivitySelectOption,
  InspirationComposeTab,
} from "@/features/inspiration/types";

const title = defineModel<string>("title", { required: true });
const content = defineModel<string>("content", { required: true });
const lexicalValue = defineModel<string>("lexicalValue", { required: true });
const composeTab = defineModel<InspirationComposeTab>("composeTab", { required: true });
const statusSnapshotInput = defineModel<string>("statusSnapshotInput", { required: true });
const statusSnapshotDeviceName = defineModel<string>("statusSnapshotDeviceName", { required: true });
const selectedActivityKey = defineModel<string>("selectedActivityKey", { required: true });
const attachCurrentStatus = defineModel<boolean>("attachCurrentStatus", { required: true });
const attachStatusIncludeDeviceInfo = defineModel<boolean>("attachStatusIncludeDeviceInfo", { required: true });
const coverImageDataUrl = defineModel<string>("coverImageDataUrl", { required: true });

defineProps<{
  mobileRuntime: boolean;
  activityOptions: ActivitySelectOption[];
  activityLoading: boolean;
  selectedSnapshotPreview: string;
  submitting: boolean;
  uploadPending: boolean;
  inlineUploadPending: boolean;
  configIssues: string[];
  activityLoadError: string;
  composePreviewHtml: string;
}>();

const emit = defineEmits<{
  refreshActivities: [];
  coverFileSelected: [event: Event];
  inlineImageSelected: [event: Event];
  submit: [];
}>();

const { t } = useI18n();
</script>

<template>
  <section class="ui-section panel">
    <div class="panel-heading">
      <div class="card-title-group">
        <span class="card-icon card-icon--accent"><Sparkles :size="16" /></span>
        <h3>{{ t("app.sections.inspiration.title") }}</h3>
      </div>
    </div>

    <div class="surface-group form-stack">
      <InspirationComposeBodySection
        v-model:title="title"
        v-model:content="content"
        v-model:lexical-value="lexicalValue"
        v-model:compose-tab="composeTab"
        :cover-image-data-url="coverImageDataUrl"
        :compose-preview-html="composePreviewHtml"
        :inline-upload-pending="inlineUploadPending"
        @inline-image-selected="emit('inlineImageSelected', $event)"
      />

      <InspirationComposeStatusSection
        v-model:attach-current-status="attachCurrentStatus"
        v-model:attach-status-include-device-info="attachStatusIncludeDeviceInfo"
        v-model:status-snapshot-input="statusSnapshotInput"
        v-model:status-snapshot-device-name="statusSnapshotDeviceName"
        v-model:selected-activity-key="selectedActivityKey"
        :mobile-runtime="mobileRuntime"
        :activity-options="activityOptions"
        :activity-loading="activityLoading"
        :selected-snapshot-preview="selectedSnapshotPreview"
        :activity-load-error="activityLoadError"
        @refresh-activities="emit('refreshActivities')"
      />

      <InspirationComposeAssetsSection
        :cover-image-data-url="coverImageDataUrl"
        :config-issues="configIssues"
        :submitting="submitting"
        :upload-pending="uploadPending"
        @cover-file-selected="emit('coverFileSelected', $event)"
        @submit="emit('submit')"
      />
    </div>
  </section>
</template>
