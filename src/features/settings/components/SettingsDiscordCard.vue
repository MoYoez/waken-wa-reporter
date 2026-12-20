<script setup lang="ts">
import InputText from "primevue/inputtext";
import Message from "primevue/message";
import ToggleSwitch from "primevue/toggleswitch";
import HelpTip from "@/app/components/HelpTip.vue";
import { useI18n } from "vue-i18n";

defineProps<{
  applicationId: string;
  enabled: boolean;
  lastError?: string | null;
}>();

const emit = defineEmits<{
  updateApplicationId: [value: string];
  updateEnabled: [value: boolean];
}>();

const { t } = useI18n();
</script>

<template>
  <div class="setting-row">
    <div class="setting-copy">
      <div class="setting-name">
        <label for="settings-discord-enabled">{{ t("settings.discord.title") }}</label>
        <HelpTip :text="t('settings.discord.description')" />
      </div>
    </div>
    <ToggleSwitch
      :model-value="enabled"
      input-id="settings-discord-enabled"
      @update:model-value="emit('updateEnabled', Boolean($event))"
    />
  </div>
  <div v-if="enabled" class="setting-children">
    <div class="setting-row setting-row--field">
      <div class="setting-copy"><span>{{ t("settings.discord.appId") }}</span></div>
      <InputText
        :model-value="applicationId"
        :aria-label="t('settings.discord.appId')"
        :placeholder="t('settings.discord.appIdPlaceholder')"
        @update:model-value="emit('updateApplicationId', $event ?? '')"
      />
    </div>
    <Message v-if="lastError" severity="warn" :closable="false">{{ lastError }}</Message>
  </div>
</template>
