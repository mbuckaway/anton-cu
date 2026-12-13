import type { ComponentType } from "react";
import spec from "./control-spec.json";
import PanelDashboard from "./01-panel-dashboard";
import ComputerApps from "./02-computer-apps";
import PermissionsOnboarding from "./03-permissions-onboarding";
import BrowserBridge from "./04-browser-bridge";
import AgentConnections from "./05-agent-connections";
import RecordingHud from "./06-recording-hud";
import OperationPreview from "./07-operation-preview";
import SettingsUpdates from "./08-settings-updates";
import SecurityLocalOnly from "./09-security-local-only";

export type ControlSpec = {
  testid: string;
  role: string;
  kind: string;
  owner: string;
  origin: string;
  default: string | boolean | null;
  states: string[];
  visibleWhen: string | null;
  enabledWhen: string | null;
  action: string;
  copyKey: string;
};

export type Screen = {
  number: string;
  slug: string;
  title: string;
  description: string;
  surface: string;
  origin: string;
  controls: ControlSpec[];
  testIds: string[];
  Component: ComponentType;
};

// The spec is the single source of truth for order, identity and semantics
// (mockups/src/screens/control-spec.json). This module only binds slugs to components.
const components: Record<string, ComponentType> = {
  "01-panel-dashboard": PanelDashboard,
  "02-computer-apps": ComputerApps,
  "03-permissions-onboarding": PermissionsOnboarding,
  "04-browser-bridge": BrowserBridge,
  "05-agent-connections": AgentConnections,
  "06-recording-hud": RecordingHud,
  "07-operation-preview": OperationPreview,
  "08-settings-updates": SettingsUpdates,
  "09-security-local-only": SecurityLocalOnly,
};

export const screens: Screen[] = spec.screens.map((screen) => {
  const Component = components[screen.slug];
  if (!Component) {
    throw new Error(`control-spec.json: no component registered for route "${screen.slug}"`);
  }
  return {
    number: screen.number,
    slug: screen.slug,
    title: screen.title,
    description: screen.description,
    surface: screen.surface,
    origin: screen.origin,
    controls: screen.controls,
    testIds: screen.controls.map((control) => control.testid),
    Component,
  };
});

export const chrome = spec.chrome;

export function findScreen(slug: string | null): Screen | undefined {
  return screens.find((screen) => screen.slug === slug);
}

export function screenHref(slug: string, theme?: "light" | "dark"): string {
  return `#/${slug}${theme ? `?theme=${theme}` : ""}`;
}
