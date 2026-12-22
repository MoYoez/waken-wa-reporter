<script setup lang="ts">
import InputText from "primevue/inputtext";
import Password from "primevue/password";
import ToggleSwitch from "primevue/toggleswitch";
import { ChevronRight, Link2 } from "@lucide/vue";
import { useI18n } from "vue-i18n";

import HelpTip from "@/app/components/HelpTip.vue";
import ConnectionAuthorizeSection from "@/features/settings/components/ConnectionAuthorizeSection.vue";
import ConnectionImportSection from "@/features/settings/components/ConnectionImportSection.vue";
import { useConnectionPanel } from "@/features/settings/composables/useConnectionPanel";
import type { ClientCapabilities, ClientConfig } from "@/types";

const props = defineProps<{
  modelValue: ClientConfig;
  capabilities: ClientCapabilities;
  variant?: "default" | "onboarding";
  verifiedGeneratedHashKey?: string;
}>();

const emit = defineEmits<{
  "update:modelValue": [value: ClientConfig];
  imported: [message: string];
}>();

const { t } = useI18n();

const {
  authorization,
  currentGeneratedHashKey,
  fieldIssues,
  importConfig,
  importPayload,
  isOnboarding,
  qrScanInProgress,
  qrScanSupported,
  cancelImportConfigQrScan,
  reporterSupported,
  scanImportConfigQr,
  updateField,
} = useConnectionPanel(props, {
  onUpdateModelValue: (value) => emit("update:modelValue", value),
  onImported: (message) => emit("imported", message),
});
</script>

<template>
  <section class="panel" :class="{ 'ui-section': !isOnboarding }">
    <div v-if="!isOnboarding" class="panel-heading">
      <div class="card-title-group">
        <span class="card-icon card-icon--accent"><Link2 :size="16" /></span>
        <h3>{{ t("connectionPanel.title") }}</h3>
      </div>
    </div>

    <ConnectionImportSection
      v-if="isOnboarding"
      v-model:text="importPayload.text"
      :can-scan-qr="qrScanSupported"
      :scan-qr-loading="qrScanInProgress"
      @import="importConfig"
      @scan-qr="scanImportConfigQr"
      @cancel-scan-qr="cancelImportConfigQrScan"
    />

    <div :class="{ 'surface-group surface-group--stack': !isOnboarding }">
      <div class="setting-list">
        <div
          class="setting-row setting-row--field"
          :class="{ 'setting-row--has-error': !isOnboarding && Boolean(fieldIssues.baseUrl) }"
        >
          <div class="setting-copy"><span>{{ t("connectionPanel.fields.baseUrl") }}</span></div>
          <div class="setting-control">
            <InputText
              :model-value="modelValue.baseUrl"
              :invalid="!isOnboarding && Boolean(fieldIssues.baseUrl)"
              :aria-label="t('connectionPanel.fields.baseUrl')"
              :placeholder="t('connectionPanel.placeholders.baseUrl')"
              @update:model-value="updateField('baseUrl', $event ?? '')"
            />
            <small v-if="!isOnboarding && fieldIssues.baseUrl" class="field-help field-help-danger">
              {{ fieldIssues.baseUrl }}
            </small>
          </div>
        </div>
        <ConnectionAuthorizeSection
          :user-code="authorization.userCode.value"
          :starting="authorization.starting.value"
          @start="authorization.start"
          @cancel="authorization.cancel"
        />
        <div
          class="setting-row setting-row--field"
          :class="{ 'setting-row--has-error': !isOnboarding && Boolean(fieldIssues.apiToken) }"
        >
          <div class="setting-copy"><span>{{ t("connectionPanel.fields.apiToken") }}</span></div>
          <div class="setting-control">
            <Password
              :model-value="modelValue.apiToken"
              :invalid="!isOnboarding && Boolean(fieldIssues.apiToken)"
              :aria-label="t('connectionPanel.fields.apiToken')"
              :placeholder="t('connectionPanel.placeholders.apiToken')"
              fluid
              toggle-mask
              :feedback="false"
              @update:model-value="updateField('apiToken', $event)"
            />
            <small v-if="!isOnboarding && fieldIssues.apiToken" class="field-help field-help-danger">
              {{ fieldIssues.apiToken }}
            </small>
          </div>
        </div>
        <div class="setting-row setting-row--field">
          <div class="setting-copy"><span>{{ t("connectionPanel.fields.deviceName") }}</span></div>
          <InputText
            :model-value="modelValue.device"
            :aria-label="t('connectionPanel.fields.deviceName')"
            :placeholder="t('connectionPanel.placeholders.deviceName')"
            @update:model-value="updateField('device', $event ?? '')"
          />
        </div>
        <div v-if="!isOnboarding" class="setting-row setting-row--field">
          <div class="setting-copy">
            <div class="setting-name">
              <span>{{ t("connectionPanel.fields.generatedHashKey") }}</span>
              <HelpTip :text="t('connectionPanel.help.generatedHashKey')" />
            </div>
          </div>
          <span class="setting-value setting-value--mono">{{ currentGeneratedHashKey || "-" }}</span>
        </div>
      </div>

      <template v-if="!isOnboarding">
        <div class="disclosure-group">
          <details class="disclosure">
            <summary><ChevronRight :size="14" class="disclosure-icon" />{{ t("connectionPanel.sections.import") }}</summary>
            <div class="disclosure-body">
              <ConnectionImportSection
                v-model:text="importPayload.text"
                :can-scan-qr="qrScanSupported"
                :scan-qr-loading="qrScanInProgress"
                @import="importConfig"
                @scan-qr="scanImportConfigQr"
                @cancel-scan-qr="cancelImportConfigQrScan"
              />
            </div>
          </details>

          <details class="disclosure">
            <summary><ChevronRight :size="14" class="disclosure-icon" />{{ t("connectionPanel.sections.network") }}</summary>
            <div class="disclosure-body setting-list">
              <div v-if="reporterSupported" class="setting-row">
                <div class="setting-copy">
                  <div class="setting-name">
                    <label for="settings-use-system-proxy">{{ t("connectionPanel.fields.useSystemProxy") }}</label>
                    <HelpTip :text="t('connectionPanel.help.useSystemProxy')" />
                  </div>
                </div>
                <ToggleSwitch
                  :model-value="modelValue.useSystemProxy"
                  input-id="settings-use-system-proxy"
                  @update:model-value="updateField('useSystemProxy', Boolean($event))"
                />
              </div>
              <div class="setting-row setting-row--field">
                <div class="setting-copy">
                  <div class="setting-name">
                    <span>{{ t("connectionPanel.fields.proxyUrl") }}</span>
                    <HelpTip :text="t('connectionPanel.help.proxyUrl')" />
                  </div>
                </div>
                <InputText
                  :model-value="modelValue.proxyUrl"
                  :aria-label="t('connectionPanel.fields.proxyUrl')"
                  :placeholder="t('connectionPanel.placeholders.proxyUrl')"
                  @update:model-value="updateField('proxyUrl', $event ?? '')"
                />
              </div>
            </div>
          </details>
        </div>
      </template>
    </div>
  </section>
</template>
