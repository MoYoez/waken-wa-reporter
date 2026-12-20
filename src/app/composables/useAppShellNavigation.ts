import { computed, ref, type ComputedRef } from "vue";
import { House, Lightbulb, ScrollText, Settings, SquarePen } from "@lucide/vue";

import type { AppSection, SectionNavItem } from "@/app/types";

interface UseAppShellNavigationOptions {
  t: (key: string, params?: Record<string, unknown>) => string;
  reporterSupported: ComputedRef<boolean>;
}

export function useAppShellNavigation(options: UseAppShellNavigationOptions) {
  const activeSection = ref<AppSection>("overview");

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
      key: "settings",
      title: options.t("app.sections.settings.title"),
      icon: Settings,
    },
  ]);

  const visibleSections = computed(() =>
    sections.value.filter((section) => !section.requiresRealtime || options.reporterSupported.value),
  );

  function ensureVisibleSection() {
    if (!visibleSections.value.some((section) => section.key === activeSection.value)) {
      activeSection.value = visibleSections.value[0]?.key ?? "overview";
    }
  }

  function selectSection(section: AppSection) {
    activeSection.value = section;
  }

  return {
    activeSection,
    ensureVisibleSection,
    selectSection,
    visibleSections,
  };
}
