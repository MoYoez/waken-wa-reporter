import { translate } from "../../i18n";
import type { ClientCapabilities, ClientConfig } from "../../types";

const DEFAULT_CAPABILITIES: ClientCapabilities = {
  realtimeReporter: true,
  neteaseNativeSmtc: false,
  tray: true,
  platformSelfTest: true,
  plugins: true,
  pluginFolder: true,
  autostart: true,
  qrImport: false,
  persistentNotification: false,
  updater: true,
  devtools: true,
};

export interface ConnectionFieldIssues {
  baseUrl: string | null;
  apiToken: string | null;
}

export function getConnectionFieldIssues(
  config: Pick<ClientConfig, "baseUrl" | "apiToken">,
): ConnectionFieldIssues {
  return {
    baseUrl: getBaseUrlIssue(config.baseUrl),
    apiToken: config.apiToken.trim() ? null : translate("validation.apiTokenRequired"),
  };
}

export function validateConfig(
  config: ClientConfig,
  capabilities: ClientCapabilities = DEFAULT_CAPABILITIES,
) {
  const issues: string[] = [];
  const fieldIssues = getConnectionFieldIssues(config);

  if (fieldIssues.baseUrl) {
    issues.push(fieldIssues.baseUrl);
  }

  if (fieldIssues.apiToken) {
    issues.push(fieldIssues.apiToken);
  }

  if (capabilities.realtimeReporter) {
    if (!Number.isFinite(config.pollIntervalMs) || config.pollIntervalMs < 1000) {
      issues.push(translate("validation.pollIntervalMin"));
    }

    if (!Number.isFinite(config.heartbeatIntervalMs) || config.heartbeatIntervalMs < 0) {
      issues.push(translate("validation.heartbeatNonNegative"));
    }
  }

  return issues;
}

function getBaseUrlIssue(baseUrl: string): string | null {
  if (!baseUrl.trim()) {
    return translate("validation.baseUrlRequired");
  }

  try {
    const url = new URL(baseUrl.trim());
    if (!["http:", "https:"].includes(url.protocol)) {
      return translate("validation.baseUrlProtocol");
    }
  } catch {
    return translate("validation.baseUrlInvalid");
  }

  return null;
}
