<script setup lang="ts">
import { useI18n } from "vue-i18n";
import Button from "primevue/button";
import { BookOpen, RefreshCw } from "@lucide/vue";

import InspirationComposeCard from "@/features/inspiration/components/InspirationComposeCard.vue";
import InspirationEntryDialog from "@/features/inspiration/components/InspirationEntryDialog.vue";
import InspirationEntryListCard from "@/features/inspiration/components/InspirationEntryListCard.vue";
import { useInspirationWorkspace } from "@/features/inspiration/composables/useInspirationWorkspace";
import type { ClientCapabilities, ClientConfig, PendingApprovalInfo } from "@/types";

const props = defineProps<{
  config: ClientConfig;
  capabilities: ClientCapabilities;
}>();

const emit = defineEmits<{
  pendingApproval: [info: PendingApprovalInfo];
  keyVerified: [generatedHashKey: string];
}>();

const { t } = useI18n();

const {
  activityLoadError,
  activityLoading,
  activityOptions,
  attachCurrentStatus,
  attachStatusIncludeDeviceInfo,
  compose,
  composePreviewHtml,
  composeTab,
  configIssues,
  entryCards,
  entryCountLabel,
  hasMoreEntries,
  inlineImageDataUrl,
  inlineUploadPending,
  loadActivityOptions,
  loadError,
  loading,
  loadingMore,
  loadMoreEntries,
  mobileRuntime,
  onCoverFileSelected,
  onInlineImageSelected,
  openEntry,
  refreshEntries,
  selectedActivityKey,
  selectedEntry,
  selectedEntryCreatedAtLabel,
  selectedEntryHtml,
  selectedEntryImageUrl,
  selectedEntryVisible,
  selectedSnapshotPreview,
  statusSnapshotDeviceName,
  statusSnapshotInput,
  submitting,
  submitEntry,
  uploadPending,
} = useInspirationWorkspace(props, {
  onPendingApproval: (info) => emit("pendingApproval", info),
  onKeyVerified: (generatedHashKey) => emit("keyVerified", generatedHashKey),
});
</script>

<template>
  <div class="workspace-grid">
    <header class="page-header">
      <h2>{{ t("app.sections.inspiration.title") }}</h2>
    </header>

    <div class="card-flex-row card-flex-row--split">
      <InspirationComposeCard
        class="card-slot card-slot--main"
        v-model:title="compose.title"
        v-model:content="compose.content"
        v-model:lexical-value="compose.contentLexical"
        v-model:compose-tab="composeTab"
        v-model:status-snapshot-input="statusSnapshotInput"
        v-model:status-snapshot-device-name="statusSnapshotDeviceName"
        v-model:selected-activity-key="selectedActivityKey"
        v-model:attach-current-status="attachCurrentStatus"
        v-model:attach-status-include-device-info="attachStatusIncludeDeviceInfo"
        v-model:cover-image-data-url="inlineImageDataUrl"
        :mobile-runtime="mobileRuntime"
        :activity-options="activityOptions"
        :activity-loading="activityLoading"
        :selected-snapshot-preview="selectedSnapshotPreview"
        :submitting="submitting"
        :upload-pending="uploadPending"
        :inline-upload-pending="inlineUploadPending"
        :config-issues="configIssues"
        :activity-load-error="activityLoadError"
        :compose-preview-html="composePreviewHtml"
        @refresh-activities="loadActivityOptions"
        @cover-file-selected="onCoverFileSelected"
        @inline-image-selected="onInlineImageSelected"
        @submit="submitEntry"
      />

      <section class="ui-section panel card-slot card-slot--side">
        <div class="panel-heading">
          <div class="card-title-group">
            <span class="card-icon"><BookOpen :size="16" /></span>
            <h3>{{ t("inspiration.list.title") }}</h3>
          </div>
          <div class="actions-row">
            <small v-if="entryCards.length">{{ entryCountLabel }}</small>
            <Button
              v-tooltip.top="t('inspiration.buttons.refresh')"
              severity="secondary"
              text
              size="small"
              :aria-label="t('inspiration.buttons.refresh')"
              :loading="loading"
              @click="refreshEntries"
            >
              <template #icon><RefreshCw :size="16" /></template>
            </Button>
          </div>
        </div>
        <InspirationEntryListCard
          :entries="entryCards"
          :loading="loading"
          :load-error="loadError"
          :has-more-entries="hasMoreEntries"
          :loading-more="loadingMore"
          @open="openEntry"
          @load-more="loadMoreEntries"
        />
      </section>
    </div>

    <InspirationEntryDialog
      v-model:visible="selectedEntryVisible"
      :entry="selectedEntry"
      :created-at-label="selectedEntryCreatedAtLabel"
      :image-url="selectedEntryImageUrl"
      :content-html="selectedEntryHtml"
    />
  </div>
</template>
