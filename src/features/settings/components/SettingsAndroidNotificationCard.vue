<script setup lang="ts">
import Button from "primevue/button";
import ToggleSwitch from "primevue/toggleswitch";
import HelpTip from "@/app/components/HelpTip.vue";
import { useI18n } from "vue-i18n";

defineProps<{
  enabled: boolean;
  permissionGranted: boolean;
  permissionLoading: boolean;
}>();

const emit = defineEmits<{
  updateEnabled: [value: boolean];
  requestPermission: [];
}>();

const { t } = useI18n();
</script>

<template>
  <section class="panel">
    <div class="panel-heading">
      <h3>{{ t("settings.notification.title") }}</h3>
    </div>
    <div class="setting-list">
      <div class="setting-row">
        <div class="setting-copy">
          <div class="setting-name">
            <label for="android-reporter-notification">{{ t("settings.notification.persistent") }}</label>
            <HelpTip :text="t('settings.notification.persistentHelp')" />
          </div>
          <small v-if="enabled && !permissionGranted" class="field-help-error">
            {{ t("settings.notification.permissionRequired") }}
          </small>
        </div>
        <ToggleSwitch
          :model-value="enabled"
          input-id="android-reporter-notification"
          @update:model-value="emit('updateEnabled', Boolean($event))"
        />
      </div>
      <div v-if="!permissionGranted" class="setting-row">
        <div class="setting-copy"><span>{{ t("settings.notification.permission") }}</span></div>
        <Button
          :label="t('settings.notification.grant')"
          severity="secondary"
          size="small"
          :loading="permissionLoading"
          @click="emit('requestPermission')"
        />
      </div>
    </div>
  </section>
</template>
