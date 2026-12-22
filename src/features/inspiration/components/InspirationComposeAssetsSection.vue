<script setup lang="ts">
import { computed, ref } from "vue";
import Button from "primevue/button";
import { ImagePlus } from "@lucide/vue";
import { useI18n } from "vue-i18n";

const props = defineProps<{
  coverImageDataUrl: string;
  configIssues: string[];
  submitting: boolean;
  uploadPending: boolean;
}>();

const emit = defineEmits<{
  coverFileSelected: [event: Event];
  submit: [];
}>();

const { t } = useI18n();
const coverInput = ref<HTMLInputElement | null>(null);

const hasConfigIssues = computed(() => props.configIssues.length > 0);
const configIssuesTooltip = computed(() =>
  props.configIssues.length ? props.configIssues.join("\n") : t("inspiration.configIssues"),
);
</script>

<template>
  <div class="compose-footer">
    <div class="actions-row">
      <input
        ref="coverInput"
        type="file"
        accept="image/png,image/jpeg,image/webp,image/gif"
        class="sr-only"
        @change="emit('coverFileSelected', $event)"
      />
      <img
        v-if="coverImageDataUrl"
        class="cover-thumb"
        :src="coverImageDataUrl"
        :alt="t('inspiration.imageAlt.coverPreview')"
      />
      <Button
        :label="coverImageDataUrl ? t('inspiration.buttons.changeCover') : t('inspiration.buttons.selectCover')"
        severity="secondary"
        @click="coverInput?.click()"
      >
        <template #icon><ImagePlus :size="16" /></template>
      </Button>
    </div>
    <span
      v-tooltip.top="{ value: configIssuesTooltip, disabled: !hasConfigIssues }"
      class="action-tooltip-wrap"
    >
      <Button
        :label="t('inspiration.buttons.submit')"
        :loading="submitting || uploadPending"
        :disabled="hasConfigIssues"
        @click="emit('submit')"
      />
    </span>
  </div>
</template>
