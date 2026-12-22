import { computed, ref, type ComputedRef } from "vue";
import { House, Lightbulb, Puzzle, ScrollText, Settings, SquarePen } from "@lucide/vue";

import type { AppSection, SectionNavItem } from "@/app/types";

interface UseAppShellNavigationOptions {
  t: (key: string, params?: Record<string, unknown>) => string;
  reporterSupported: ComputedRef<boolean>;
  pluginsSupported: ComputedRef<boolean>;
}

export function useAppShellNavigation(options: UseAppShellNavigationOptions) {
  const activeSection = ref<AppSection>("overview");
  const activePluginId = ref<string | null>(null);

  const sections = computed<SectionNavItem[]>(() => [
    {
      key: "overview",
      title: options.t("app.sections.overview.title"),
      icon: House,
    },
    {
      key: "inspiration",
      title: options.t("app.sections.inspiration.title"),
      icon: Lightbulb,
    },
    {
      key: "activity",
      title: options.t("app.sections.activity.title"),
      icon: SquarePen,
    },
    {
      key: "realtime",
      title: options.t("app.sections.realtime.title"),
      icon: ScrollText,
      requiresRealtime: true,
    },
    {
      key: "extensions",
      title: options.t("app.sections.extensions.title"),
      icon: Puzzle,
      requiresPlugins: true,
    },
    {
      key: "settings",
      title: options.t("app.sections.settings.title"),
      icon: Settings,
    },
  ]);

  const visibleSections = computed(() =>
    sections.value.filter(
      (section) =>
        (!section.requiresRealtime || options.reporterSupported.value) &&
        (!section.requiresPlugins || options.pluginsSupported.value),
    ),
  );

  function ensureVisibleSection() {
    if (!visibleSections.value.some((section) => section.key === activeSection.value)) {
      activeSection.value = visibleSections.value[0]?.key ?? "overview";
      activePluginId.value = null;
    }
  }

  function selectSection(section: AppSection) {
    activeSection.value = section;
    activePluginId.value = null;
  }

  function selectPlugin(pluginId: string | null) {
    activeSection.value = "extensions";
    activePluginId.value = pluginId;
  }

  return {
    activePluginId,
    activeSection,
    ensureVisibleSection,
    selectPlugin,
    selectSection,
    visibleSections,
  };
}
