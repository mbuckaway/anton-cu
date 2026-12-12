import type { ComponentType } from "react";
import PanelDashboard from "./01-panel-dashboard";
import ComputerApps from "./02-computer-apps";
import PermissionsOnboarding from "./03-permissions-onboarding";
import BrowserBridge from "./04-browser-bridge";
import AgentConnections from "./05-agent-connections";
import RecordingHud from "./06-recording-hud";
import OperationPreview from "./07-operation-preview";
import SettingsUpdates from "./08-settings-updates";
import SecurityLocalOnly from "./09-security-local-only";

export type Screen = {
  number: string;
  slug: string;
  title: string;
  description: string;
  testIds: string[];
  Component: ComponentType;
};

export const screens: Screen[] = [
  {
    number: "01",
    slug: "01-panel-dashboard",
    title: "Menu-bar panel",
    description:
      "The dashboard the menu-bar item opens: computer apps, browser connection, local agents, permissions, and update status.",
    testIds: [
      "panel-dashboard",
      "security-line",
      "toggle-computer-apps",
      "toggle-browser-connection",
      "toggle-safari-mcp",
      "safari-mcp-status",
      "safari-automation-status",
      "check-safari-automation",
      "toggle-agent-claude",
      "toggle-agent-codex",
      "toggle-agent-gemini",
      "toggle-agent-kimi",
      "restart-safari-dialog",
      "check-safari-restart",
      "dismiss-restart-safari",
      "open-safari",
      "grant-permissions",
      "open-settings",
      "check-updates",
    ],
    Component: PanelDashboard,
  },
  {
    number: "02",
    slug: "02-computer-apps",
    title: "Computer apps",
    description:
      "Desktop-access toggle, the safety warning, TCC permission rows, and the capability list the service enables.",
    testIds: [
      "toggle-desktop-access",
      "permission-accessibility",
      "open-accessibility-settings",
      "open-screen-recording-settings",
      "permission-input-monitoring",
      "permission-full-disk-access",
      "open-full-disk-access-settings",
      "check-updates",
    ],
    Component: ComputerApps,
  },
  {
    number: "03",
    slug: "03-permissions-onboarding",
    title: "Permissions onboarding",
    description:
      "The floating onboarding card and its System Settings guide: Accessibility, Screen Recording, drag-the-app, and Finish & apply.",
    testIds: [
      "onboarding-card",
      "onboarding-guide",
      "close-onboarding",
      "permissions-turned-on",
      "permissions-finish",
      "settings-accessibility-toggle",
      "onboarding-permission-full-disk-access",
    ],
    Component: PermissionsOnboarding,
  },
  {
    number: "04",
    slug: "04-browser-bridge",
    title: "Browser bridge",
    description:
      "Presentation-only seam (RD-10): the four bridge states, browser picker, and loopback/authenticated security line; no bridge daemon, extension install, status poll, or network call.",
    testIds: [
      "browser-bridge",
      "bridge-state-not-installed",
      "bridge-state-verifying",
      "bridge-state-connected",
      "bridge-state-failed",
      "choose-chrome",
      "choose-edge",
      "install-extension",
      "safari-support",
      "safari-setup-steps",
      "copy-safari-setup",
      "continue-verification",
      "pin-extension",
      "reinstall-extension",
      "retry-connection",
      "open-advanced-settings",
      "local-service-address",
    ],
    Component: BrowserBridge,
  },
  {
    number: "05",
    slug: "05-agent-connections",
    title: "Agent connections",
    description:
      "Detected local agents, connect switches, the restart hint, and the copyable MCP stdio setup.",
    testIds: [
      "agent-connections",
      "agents-detected",
      "agents-none",
      "agent-claude",
      "agent-codex",
      "agent-gemini",
      "agent-kimi",
      "agent-other",
      "toggle-agent-claude",
      "toggle-agent-codex",
      "toggle-agent-gemini",
      "toggle-agent-kimi",
      "rescan-agents",
      "copy-mcp-command",
      "copy-mcp-json",
    ],
    Component: AgentConnections,
  },
  {
    number: "06",
    slug: "06-recording-hud",
    title: "Recording HUD",
    description:
      "The opt-in recording pill: elapsed timer, stop, discard with confirmation, and the local-only consent note.",
    testIds: [
      "recording-hud",
      "hud-grip",
      "recording-timer",
      "stop-recording",
      "discard-recording",
      "cancel-discard",
      "confirm-discard",
    ],
    Component: RecordingHud,
  },
  {
    number: "07",
    slug: "07-operation-preview",
    title: "Operation preview",
    description:
      "The floating live preview of the agent's target, with waiting/live/unavailable states and local-only framing.",
    testIds: [
      "preview-window",
      "preview-close",
      "preview-state-waiting",
      "preview-state-live",
      "preview-state-unavailable",
      "preview-retry",
      "preview-retry-paused",
    ],
    Component: OperationPreview,
  },
  {
    number: "08",
    slug: "08-settings-updates",
    title: "Settings & updates",
    description:
      "Proposal: general settings, user-initiated GitHub Release updates, privacy status, and About.",
    testIds: [
      "settings-updates",
      "toggle-launch-at-login",
      "choose-menu-bar-icon",
      "settings-check-updates",
      "update-state",
      "privacy-telemetry",
      "privacy-cloud",
      "privacy-loopback",
    ],
    Component: SettingsUpdates,
  },
  {
    number: "09",
    slug: "09-security-local-only",
    title: "Security & privacy",
    description:
      "Proposal: the product's local-only posture — no telemetry, no cloud, loopback-only listeners, permissions, bridge authentication, and the threat model.",
    testIds: [
      "security-local-only",
      "security-row-telemetry",
      "security-row-cloud",
      "security-row-loopback",
      "security-row-remote",
      "security-row-recording",
      "permission-accessibility",
      "permission-screen-recording",
      "permission-input-monitoring",
      "permission-full-disk-access",
      "bridge-loopback",
      "bridge-token",
      "bridge-cloud",
    ],
    Component: SecurityLocalOnly,
  },
];

export function findScreen(slug: string | null): Screen | undefined {
  return screens.find((screen) => screen.slug === slug);
}

export function screenHref(slug: string, theme?: "light" | "dark"): string {
  return `#/${slug}${theme ? `?theme=${theme}` : ""}`;
}
