<script setup lang="ts">
import Button from "primevue/button";
import Select from "primevue/select";
import ToggleSwitch from "primevue/toggleswitch";
import { SlidersHorizontal } from "@lucide/vue";
import { useI18n } from "vue-i18n";

import HelpTip from "@/app/components/HelpTip.vue";
import {
  localeOptions,
  type SupportedLocale,
} from "@/i18n";

defineProps<{
  locale: SupportedLocale;
  localeRestartRequired: boolean;
  restarting: boolean;
  autostartSupported: boolean;
  launchOnStartup: boolean;
  devtoolsSupported: boolean;
  devtoolsEnabled: boolean;
}>();

const emit = defineEmits<{
  updateLocale: [value: SupportedLocale];
  updateLaunchOnStartup: [value: boolean];
  updateDevtoolsEnabled: [value: boolean];
  openDevtools: [];
  restartApp: [];
}>();

const { t } = useI18n();
</script>

<template>
  <section class="ui-section panel">
    <div class="panel-heading">
      <div class="card-title-group">
        <span class="card-icon"><SlidersHorizontal :size="16" /></span>
        <h3>{{ t("settings.general.title") }}</h3>
      </div>
    </div>
    <div class="surface-group setting-list">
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
      <div v-if="devtoolsSupported" class="setting-row">
        <div class="setting-copy">
          <div class="setting-name">
            <label for="settings-devtools-enabled">{{ t("settings.general.devtools") }}</label>
            <HelpTip :text="t('settings.general.devtoolsHelp')" />
          </div>
        </div>
        <ToggleSwitch
          :model-value="devtoolsEnabled"
          input-id="settings-devtools-enabled"
          @update:model-value="emit('updateDevtoolsEnabled', Boolean($event))"
        />
      </div>
      <div v-if="devtoolsSupported && devtoolsEnabled" class="setting-row setting-row--child">
        <div class="setting-copy">
          <small>{{ t("settings.general.devtoolsHint") }}</small>
        </div>
        <Button
          :label="t('settings.general.openDevtools')"
          severity="secondary"
          size="small"
          @click="emit('openDevtools')"
        />
      </div>
    </div>
  </section>
</template>
