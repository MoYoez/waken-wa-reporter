<script setup lang="ts">
import { ref } from "vue";
import Button from "primevue/button";
import { ImagePlus } from "@lucide/vue";
import { useI18n } from "vue-i18n";

defineProps<{
  coverImageDataUrl: string;
  submitting: boolean;
  uploadPending: boolean;
}>();

const emit = defineEmits<{
  coverFileSelected: [event: Event];
  submit: [];
}>();

const { t } = useI18n();
const coverInput = ref<HTMLInputElement | null>(null);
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
    <Button
      :label="t('inspiration.buttons.submit')"
      :loading="submitting || uploadPending"
      @click="emit('submit')"
    />
  </div>
</template>
