<script setup lang="ts">
import Button from "primevue/button";
import Image from "primevue/image";
import Message from "primevue/message";
import { useI18n } from "vue-i18n";

import type { InspirationEntryCardView } from "@/features/inspiration/types";
import type { InspirationEntry } from "@/types";

defineProps<{
  entries: InspirationEntryCardView[];
  loading: boolean;
  loadError: string;
  hasMoreEntries: boolean;
  loadingMore: boolean;
}>();

const emit = defineEmits<{
  open: [entry: InspirationEntry];
  loadMore: [];
}>();

const { t } = useI18n();
</script>

<template>
  <Message v-if="loadError" severity="error" :closable="false">{{ loadError }}</Message>
  <div v-if="entries.length" class="entry-list">
    <article
      v-for="(item, index) in entries"
      :key="`inspiration-${item.entry.id ?? 'na'}-${item.entry.createdAt}-${index}`"
      class="surface-group entry-card entry-card-button"
      @click="emit('open', item.entry)"
    >
      <div class="entry-header">
        <h4>{{ item.entry.title || t("inspiration.common.untitledEntry") }}</h4>
        <small>{{ item.createdAtLabel }}</small>
      </div>
      <Image
        v-if="item.previewImageUrl"
        :src="item.previewImageUrl"
        :alt="t('inspiration.imageAlt.entryAttachment')"
        image-class="entry-preview-image"
      />
      <p v-if="item.previewText" class="entry-content">{{ item.previewText }}</p>
      <p v-if="item.entry.statusSnapshot" class="status-snapshot">{{ item.entry.statusSnapshot }}</p>
    </article>
  </div>
  <div v-else-if="!loading && !loadError" class="surface-group">
    <p class="muted-copy">{{ t("inspiration.list.empty") }}</p>
  </div>
  <div v-if="entries.length && hasMoreEntries" class="entry-list-actions">
    <Button
      :label="t('inspiration.list.loadMore')"
      severity="secondary"
      text
      size="small"
      :loading="loadingMore"
      @click="emit('loadMore')"
    />
  </div>
</template>
