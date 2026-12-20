import type { Component } from "vue";

export type AppSection = "overview" | "settings" | "activity" | "realtime" | "inspiration";

export interface SectionNavItem {
  key: AppSection;
  title: string;
  icon: Component;
  requiresRealtime?: boolean;
}

export interface SingleInstanceAttemptPayload {
  args: string[];
  cwd: string;
}
