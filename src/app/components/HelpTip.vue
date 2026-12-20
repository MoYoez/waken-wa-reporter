<script setup lang="ts">
import { ref } from "vue";
import Popover from "primevue/popover";
import { CircleHelp } from "@lucide/vue";
import { useI18n } from "vue-i18n";

defineProps<{
  text: string;
}>();

const { t } = useI18n();
const popover = ref<InstanceType<typeof Popover> | null>(null);
const pinned = ref(false);

// Mouse hover previews the tip; a click or tap pins it until an outside click.
function onPointerEnter(event: PointerEvent) {
  if (event.pointerType === "mouse") popover.value?.show(event);
}

function onPointerLeave(event: PointerEvent) {
  if (event.pointerType === "mouse" && !pinned.value) popover.value?.hide();
}

function onClick(event: MouseEvent) {
  pinned.value = !pinned.value;
  if (pinned.value) {
    popover.value?.show(event);
  } else {
    popover.value?.hide();
  }
}
</script>

<template>
  <button
    type="button"
    class="help-tip"
    :aria-label="t('app.help')"
    @pointerenter="onPointerEnter"
    @pointerleave="onPointerLeave"
    @click="onClick"
  >
    <CircleHelp :size="14" />
  </button>
  <Popover ref="popover" class="help-tip-popover" @hide="pinned = false">
    {{ text }}
  </Popover>
</template>
