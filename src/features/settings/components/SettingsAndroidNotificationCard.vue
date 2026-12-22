<script setup lang="ts">
import Button from "primevue/button";
import ToggleSwitch from "primevue/toggleswitch";
import { Bell } from "@lucide/vue";
import HelpTip from "@/app/components/HelpTip.vue";
import { useI18n } from "vue-i18n";

defineProps<{
  enabled: boolean;
  permissionGranted: boolean;
  permissionLoading: boolean;
  ignoringBatteryOptimizations?: boolean | null;
}>();

const emit = defineEmits<{
  updateEnabled: [value: boolean];
  requestPermission: [];
  openBatterySettings: [];
}>();

const { t } = useI18n();
</script>

<template>
  <section class="ui-section panel">
    <div class="panel-heading">
      <div class="card-title-group">
        <span class="card-icon"><Bell :size="16" /></span>
        <h3>{{ t("settings.notification.title") }}</h3>
      </div>
    </div>
    <div class="surface-group setting-list">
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
      <div class="setting-row">
        <div class="setting-copy">
          <div class="setting-name">
            <span>{{ t("settings.notification.battery") }}</span>
            <HelpTip :text="t('settings.notification.batteryHelp')" />
          </div>
          <small v-if="ignoringBatteryOptimizations != null">
            {{ t(ignoringBatteryOptimizations ? "settings.notification.batteryExempt" : "settings.notification.batteryOptimized") }}
          </small>
        </div>
        <Button
          :label="t('settings.notification.openBatterySettings')"
          severity="secondary"
          size="small"
          @click="emit('openBatterySettings')"
        />
      </div>
    </div>
  </section>
</template>
