<script setup lang="ts">
import { onMounted, ref } from "vue";
import Button from "primevue/button";
import Select from "primevue/select";
import ToggleSwitch from "primevue/toggleswitch";
import { useToast } from "primevue/usetoast";
import { useI18n } from "vue-i18n";

import HelpTip from "@/app/components/HelpTip.vue";
import {
  localeOptions,
  type SupportedLocale,
} from "@/i18n";
import { getServiceStatus, setServiceInstalled, type ServiceState } from "@/lib/api";

const props = defineProps<{
  locale: SupportedLocale;
  localeRestartRequired: boolean;
  restarting: boolean;
  autostartSupported: boolean;
  launchOnStartup: boolean;
}>();

const emit = defineEmits<{
  updateLocale: [value: SupportedLocale];
  updateLaunchOnStartup: [value: boolean];
  restartApp: [];
}>();

const { t } = useI18n();
const toast = useToast();

const serviceState = ref<ServiceState>("not-installed");
const serviceBusy = ref(false);

onMounted(async () => {
  if (!props.autostartSupported) return;
  const result = await getServiceStatus();
  if (result.success && result.data) serviceState.value = result.data;
});

async function toggleService(installed: boolean) {
  serviceBusy.value = true;
  const result = await setServiceInstalled(installed);
  serviceBusy.value = false;
  if (result.success && result.data) {
    serviceState.value = result.data;
    return;
  }
  toast.add({
    severity: "error",
    summary: t("settings.general.serviceFailed"),
    detail: result.error?.message,
    life: 5000,
  });
}
</script>

<template>
  <section class="panel">
    <div class="panel-heading">
      <h3>{{ t("settings.general.title") }}</h3>
    </div>
    <div class="setting-list">
      <div class="setting-row setting-row--field">
        <div class="setting-copy"><span>{{ t("settings.general.language") }}</span></div>
        <Select
          :model-value="locale"
          :options="localeOptions"
          :aria-label="t('settings.general.language')"
          option-label="label"
          option-value="value"
          @update:model-value="(value) => value && emit('updateLocale', value)"
        />
      </div>
      <div v-if="localeRestartRequired" class="setting-row setting-row--child">
        <div class="setting-copy">
          <small class="field-help-error">{{ t("settings.general.restartHint") }}</small>
        </div>
        <Button
          :label="t('settings.general.restartNow')"
          severity="secondary"
          size="small"
          :loading="restarting"
          @click="emit('restartApp')"
        />
      </div>
      <div v-if="autostartSupported" class="setting-row">
        <div class="setting-copy">
          <div class="setting-name">
            <label for="settings-launch-on-startup">{{ t("settings.general.launchOnStartup") }}</label>
            <HelpTip :text="t('settings.general.launchOnStartupHelp')" />
          </div>
        </div>
        <ToggleSwitch
          :model-value="launchOnStartup"
          input-id="settings-launch-on-startup"
          @update:model-value="emit('updateLaunchOnStartup', Boolean($event))"
        />
      </div>
      <div v-if="autostartSupported" class="setting-row">
        <div class="setting-copy">
          <div class="setting-name">
            <label for="settings-background-service">{{ t("settings.general.service") }}</label>
            <HelpTip :text="t('settings.general.serviceHelp')" />
          </div>
        </div>
        <ToggleSwitch
          :model-value="serviceState !== 'not-installed'"
          input-id="settings-background-service"
          :disabled="serviceBusy"
          @update:model-value="toggleService(Boolean($event))"
        />
      </div>
    </div>
  </section>
</template>
