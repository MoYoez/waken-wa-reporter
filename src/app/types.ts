import type { Component } from "vue";

export type AppSection =
  | "overview"
  | "settings"
  | "activity"
  | "realtime"
  | "inspiration"
  | "extensions";

export interface SectionNavItem {
  key: AppSection;
  title: string;
  icon: Component;
  requiresRealtime?: boolean;
  requiresPlugins?: boolean;
}

export interface PluginNavItem {
  id: string;
  title: string;
}

export interface SingleInstanceAttemptPayload {
  args: string[];
  cwd: string;
}
