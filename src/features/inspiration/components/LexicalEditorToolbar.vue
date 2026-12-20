<script setup lang="ts">
import { computed, type Component } from "vue";
import Button from "primevue/button";
import InputText from "primevue/inputtext";
import {
  Bold,
  Code,
  Heading,
  ImagePlus,
  Italic,
  Link,
  List,
  ListOrdered,
  Pilcrow,
  Quote,
  Redo2,
  Underline,
  Undo2,
} from "@lucide/vue";
import { useI18n } from "vue-i18n";

interface Tool {
  key: string;
  icon: Component;
  run: () => void;
  disabled?: boolean;
  active?: boolean;
  loading?: boolean;
}

const linkDraft = defineModel<string>("linkDraft", { required: true });
const showLinkInput = defineModel<boolean>("showLinkInput", { required: true });

const props = defineProps<{
  canUndo: boolean;
  canRedo: boolean;
  imagePending: boolean;
}>();

const emit = defineEmits<{
  undo: [];
  redo: [];
  setBlock: [type: "paragraph" | "heading" | "quote"];
  formatText: [type: "bold" | "italic" | "underline" | "code"];
  insertList: [type: "bullet" | "number"];
  applyLink: [];
  insertImage: [];
}>();

const { t } = useI18n();

const groups = computed<Tool[][]>(() => [
  [
    { key: "undo", icon: Undo2, run: () => emit("undo"), disabled: !props.canUndo },
    { key: "redo", icon: Redo2, run: () => emit("redo"), disabled: !props.canRedo },
  ],
  [
    { key: "paragraph", icon: Pilcrow, run: () => emit("setBlock", "paragraph") },
    { key: "heading", icon: Heading, run: () => emit("setBlock", "heading") },
    { key: "quote", icon: Quote, run: () => emit("setBlock", "quote") },
  ],
  [
    { key: "bold", icon: Bold, run: () => emit("formatText", "bold") },
    { key: "italic", icon: Italic, run: () => emit("formatText", "italic") },
    { key: "underline", icon: Underline, run: () => emit("formatText", "underline") },
    { key: "code", icon: Code, run: () => emit("formatText", "code") },
  ],
  [
    { key: "bulletList", icon: List, run: () => emit("insertList", "bullet") },
    { key: "orderedList", icon: ListOrdered, run: () => emit("insertList", "number") },
  ],
  [
    { key: "link", icon: Link, run: () => (showLinkInput.value = !showLinkInput.value), active: showLinkInput.value },
    { key: "image", icon: ImagePlus, run: () => emit("insertImage"), loading: props.imagePending },
  ],
]);
</script>

<template>
  <div class="lexical-toolbar" role="toolbar" :aria-label="t('lexicalEditor.toolbar')">
    <div v-for="(group, index) in groups" :key="index" class="tool-group">
      <Button
        v-for="tool in group"
        :key="tool.key"
        v-tooltip.top="t(`lexicalEditor.actions.${tool.key}`)"
        :aria-label="t(`lexicalEditor.actions.${tool.key}`)"
        :aria-pressed="tool.active"
        severity="secondary"
        text
        size="small"
        :class="{ 'tool-active': tool.active }"
        :disabled="tool.disabled"
        :loading="tool.loading"
        @click="tool.run"
      >
        <template #icon>
          <component :is="tool.icon" :size="16" />
        </template>
      </Button>
    </div>
  </div>

  <div v-if="showLinkInput" class="lexical-link-row">
    <InputText
      v-model="linkDraft"
      :aria-label="t('lexicalEditor.link.placeholder')"
      :placeholder="t('lexicalEditor.link.placeholder')"
      @keydown.enter.prevent="emit('applyLink')"
    />
    <Button
      :label="t('lexicalEditor.actions.applyLink')"
      severity="secondary"
      size="small"
      @click="emit('applyLink')"
    />
  </div>
</template>
