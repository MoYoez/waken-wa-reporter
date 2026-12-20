<script setup lang="ts">
import Dialog from "primevue/dialog";
import Image from "primevue/image";
import { useI18n } from "vue-i18n";

import type { InspirationEntry } from "@/types";

const visible = defineModel<boolean>("visible", { required: true });

defineProps<{
  entry: InspirationEntry | null;
  createdAtLabel: string;
  imageUrl: string;
  contentHtml: string;
}>();

const { t } = useI18n();
</script>

<template>
  <Dialog
    v-model:visible="visible"
    modal
    dismissable-mask
    :draggable="false"
    :header="entry ? (entry.title || t('inspiration.common.untitledEntry')) : ''"
    class="entry-detail-dialog"
  >
    <div v-if="entry" class="entry-detail-content">
      <small class="muted-copy">{{ createdAtLabel }}</small>
      <Image
        v-if="imageUrl"
        :src="imageUrl"
        :alt="t('inspiration.imageAlt.entryAttachment')"
        image-class="entry-detail-image"
      />
      <div v-if="contentHtml" class="entry-content markdown-content" v-html="contentHtml" />
      <p v-if="entry.statusSnapshot" class="status-snapshot">{{ entry.statusSnapshot }}</p>
    </div>
  </Dialog>
</template>
