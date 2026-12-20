<script setup lang="ts">
import { onErrorCaptured, ref } from "vue";
import { useI18n } from "vue-i18n";
import Image from "primevue/image";
import InputText from "primevue/inputtext";
import Message from "primevue/message";
import Textarea from "primevue/textarea";

import LexicalEditor from "@/features/inspiration/components/LexicalEditor.vue";
import type { InspirationComposeTab } from "@/features/inspiration/types";

const title = defineModel<string>("title", { required: true });
const content = defineModel<string>("content", { required: true });
const lexicalValue = defineModel<string>("lexicalValue", { required: true });
const composeTab = defineModel<InspirationComposeTab>("composeTab", { required: true });

defineProps<{
  coverImageDataUrl: string;
  composePreviewHtml: string;
  inlineUploadPending: boolean;
}>();

const emit = defineEmits<{
  inlineImageSelected: [event: Event];
}>();

const { t } = useI18n();
const bodyImageInput = ref<HTMLInputElement | null>(null);
const editorFaulted = ref(false);

onErrorCaptured((error, instance, info) => {
  console.error("[InspirationComposeBodySection] render error:", error, info, instance);
  editorFaulted.value = true;
  return false;
});
</script>

<template>
  <InputText
    v-model="title"
    :aria-label="t('inspiration.placeholders.title')"
    :placeholder="t('inspiration.placeholders.title')"
  />

  <div class="field-block">
    <input
      ref="bodyImageInput"
      type="file"
      accept="image/*"
      class="sr-only"
      @change="emit('inlineImageSelected', $event)"
    />
    <div class="editor-bar">
      <div class="editor-mode-tabs">
        <button
          type="button"
          class="editor-mode-tab"
          :class="{ active: composeTab === 'edit' }"
          @click="composeTab = 'edit'"
        >
          {{ t("inspiration.tabs.edit") }}
        </button>
        <button
          type="button"
          class="editor-mode-tab"
          :class="{ active: composeTab === 'preview' }"
          @click="composeTab = 'preview'"
        >
          {{ t("inspiration.tabs.preview") }}
        </button>
      </div>
    </div>
    <div v-show="composeTab === 'edit'" class="editor-tab-panel">
      <LexicalEditor
        v-if="!editorFaulted"
        v-model="content"
        v-model:lexical-value="lexicalValue"
        :placeholder="t('inspiration.placeholders.editor')"
        :image-pending="inlineUploadPending"
        @insert-image="bodyImageInput?.click()"
      />
      <div v-else class="editor-fallback">
        <Message severity="warn" :closable="false">
          {{ t("inspiration.editorFallback") }}
        </Message>
        <Textarea
          v-model="content"
          rows="12"
          auto-resize
          :placeholder="t('inspiration.placeholders.editor')"
        />
      </div>
    </div>
    <div v-show="composeTab === 'preview'" class="compose-preview">
      <div class="entry-header">
        <h4>{{ title.trim() || t("inspiration.common.untitledEntry") }}</h4>
      </div>
      <Image
        v-if="coverImageDataUrl.trim()"
        :src="coverImageDataUrl"
        :alt="t('inspiration.imageAlt.draftCover')"
        image-class="entry-detail-image"
      />
      <div
        v-if="composePreviewHtml"
        class="entry-content markdown-content"
        v-html="composePreviewHtml"
      />
      <p v-else class="muted-copy">{{ t("inspiration.previewEmpty") }}</p>
    </div>
  </div>
</template>
