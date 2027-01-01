import { cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import App from "../App";
import Dashboard from "../screens/01-panel-dashboard";
import PermissionsOnboarding from "../screens/03-permissions-onboarding";
import SettingsUpdates from "../screens/08-settings-updates";
import SecurityLocalOnly from "../screens/09-security-local-only";

function setHash(hash: string) {
  window.location.hash = hash;
}

afterEach(() => {
  cleanup();
  window.location.hash = "";
});

describe("Anton mark identity", () => {
  it("uses the Anton mark in the mockup menu bar, panel logo, and guide app row", () => {
    setHash("#/03-permissions-onboarding?variant=modern&phase=screen-recording");
    const { container } = render(
      <div>
        <div data-testid="menu-bar-host">
          <App />
        </div>
      </div>,
    );
    expect(container.querySelectorAll(".anton-mark").length).toBeGreaterThan(0);
    cleanup();

    setHash("#/01-panel-dashboard");
    const panel = render(<Dashboard />);
    expect(panel.container.querySelector(".panel__logo .anton-mark")).not.toBeNull();
    cleanup();

    setHash("#/03-permissions-onboarding?variant=modern&phase=screen-recording");
    const guide = render(<PermissionsOnboarding />);
    expect(guide.container.querySelectorAll(".guide-app-mark .anton-mark").length).toBeGreaterThan(0);
  });
});

describe("Settings and Security cleanup", () => {
  it("removes the Proposal banner and menu-bar icon chooser from Settings & About", () => {
    setHash("#/08-settings-updates");
    const { container } = render(<SettingsUpdates />);
    expect(container.textContent).not.toContain("Proposal");
    expect(container.textContent).not.toContain("Menu-bar icon");
    expect(container.querySelector('[data-testid="choose-menu-bar-icon"]')).toBeNull();
  });

  it("removes the Proposal banner from Security & privacy", () => {
    setHash("#/09-security-local-only");
    const { container } = render(<SecurityLocalOnly />);
    expect(container.textContent).not.toContain("Proposal");
  });
});

describe("Permissions guide layout and copy", () => {
  it("keeps the card and guide as separate states and owns the toggle on the guide", () => {
    setHash("#/03-permissions-onboarding?variant=modern&phase=screen-recording");
    const { container } = render(<PermissionsOnboarding />);
    const card = container.querySelector('[data-testid="onboarding-card"]');
    const guide = container.querySelector('[data-testid="onboarding-guide"]');
    expect(card).not.toBeNull();
    expect(guide).not.toBeNull();
    expect(card?.contains(guide ?? null)).toBe(false);
    expect(card?.querySelector('[data-testid="settings-accessibility-toggle"]')).toBeNull();
    expect(guide?.querySelector('[data-testid="settings-accessibility-toggle"]')).not.toBeNull();
    expect(card?.querySelector('[data-testid="guide-hint"]')).toBeNull();
    expect(guide?.querySelector('[data-testid="guide-hint"]')).not.toBeNull();
    expect(container.querySelector('[data-testid="system-settings-frame"]')).not.toBeNull();
    expect(container.querySelectorAll('[data-testid]').length).toBeGreaterThanOrEqual(17);
  });

  it("defaults to the modern 27.3+ variant and uses macOS 27.4 pane names", () => {
    setHash("#/03-permissions-onboarding?phase=accessibility");
    const modern = render(<PermissionsOnboarding />);
    const modernText = modern.container.textContent ?? "";
    expect(modernText).toContain("System & App Protection Override");
    expect(modernText).toContain("Choose App…");
    expect(modernText).not.toContain("Accessibility list");
    modern.unmount();

    setHash("#/03-permissions-onboarding?phase=screen-recording&variant=modern");
    const screen = render(<PermissionsOnboarding />);
    const screenText = screen.container.textContent ?? "";
    expect(screenText).toContain("Screen & System Audio Recording");
    expect(screenText).toContain("System Settings");
    expect(screenText).not.toContain("choose + and Choose App");
  });

  it("retains the legacy variant when explicitly requested", () => {
    setHash("#/03-permissions-onboarding?variant=legacy&phase=accessibility");
    const { container } = render(<PermissionsOnboarding />);
    expect(container.textContent).toContain("Accessibility list");
  });

  it("shows the Finish & apply action only in the screen recording phase", () => {
    setHash("#/03-permissions-onboarding?variant=modern&phase=screen-recording");
    const { container } = render(<PermissionsOnboarding />);
    expect(container.querySelector('[data-testid="permissions-apply"]')).not.toBeNull();
    fireEvent.click(container.querySelector('[data-testid="permissions-apply"]') as Element);
    expect(container.textContent).toContain("Permissions applied");
  });
});

describe("Dashboard permissions visibility", () => {
  it("shows the permissions section by default and hides it when both permissions are granted", () => {
    setHash("#/01-panel-dashboard");
    const missing = render(<Dashboard />);
    expect(missing.container.querySelector('[data-testid="grant-permissions"]')).not.toBeNull();
    missing.unmount();

    setHash("#/01-panel-dashboard?permissions=granted");
    const granted = render(<Dashboard />);
    expect(granted.container.querySelector('[data-testid="grant-permissions"]')).toBeNull();
    expect(granted.container.textContent).not.toContain("Permissions required");
  });
});
