import { act, cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import App from "../App";
import { AntonMark } from "../components/AntonMark";
import {
  Badge,
  Button,
  Card,
  CodeBlock,
  Divider,
  IconButton,
  Row,
  Section,
  SecurityLine,
  StatusRow,
} from "../components/ui";
import { findScreen, screenHref } from "../screens/registry";
import Dashboard from "../screens/01-panel-dashboard";
import ComputerApps from "../screens/02-computer-apps";
import PermissionsOnboarding from "../screens/03-permissions-onboarding";
import BrowserBridge from "../screens/04-browser-bridge";
import AgentConnections from "../screens/05-agent-connections";
import RecordingHud from "../screens/06-recording-hud";
import OperationPreview from "../screens/07-operation-preview";
import SettingsUpdates from "../screens/08-settings-updates";
import SecurityLocalOnly from "../screens/09-security-local-only";

const writeText = vi.fn();

beforeEach(() => {
  writeText.mockReset();
  writeText.mockResolvedValue(undefined);
  Object.defineProperty(navigator, "clipboard", {
    configurable: true,
    value: { writeText },
  });
  Element.prototype.scrollIntoView = vi.fn();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  window.location.hash = "";
});

function setHash(hash: string) {
  window.location.hash = hash;
}

function click(container: ParentNode, testId: string) {
  const node = container.querySelector(`[data-testid="${testId}"]`);
  expect(node, `missing ${testId}`).not.toBeNull();
  fireEvent.click(node as Element);
}

describe("App routing, gallery, and theme", () => {
  it("renders the gallery and switches themes", () => {
    setHash("#/gallery?theme=light");
    const { container, getByText } = render(<App />);
    expect(container.querySelector(".gallery")).not.toBeNull();
    fireEvent.click(getByText("Dark theme"));
    expect(document.documentElement.dataset.theme).toBe("dark");
    fireEvent.click(getByText("Light theme"));
    expect(document.documentElement.dataset.theme).toBe("light");
  });

  it("navigates screens with the review bar and hash changes", () => {
    setHash("#/01-panel-dashboard?theme=dark");
    const { container, getByText } = render(<App />);
    expect(container.querySelector('[data-testid="panel-dashboard"]')).not.toBeNull();
    fireEvent.click(getByText(/Next/));
    expect(window.location.hash).toContain("02-computer-apps");
    act(() => {
      window.dispatchEvent(new HashChangeEvent("hashchange"));
    });
    expect(container.querySelector('[data-testid="computer-apps"]')).not.toBeNull();
    fireEvent.click(getByText(/Prev/));
    expect(window.location.hash).toContain("01-panel-dashboard");
    act(() => {
      window.dispatchEvent(new HashChangeEvent("hashchange"));
    });
    expect(container.querySelector('[data-testid="panel-dashboard"]')).not.toBeNull();
    fireEvent.click(container.querySelector('[data-testid="toggle-theme"]') as Element);
    expect(window.location.hash).toContain("theme=light");
    act(() => {
      window.location.hash = "#/08-settings-updates?theme=dark";
      window.dispatchEvent(new HashChangeEvent("hashchange"));
    });
    expect(container.querySelector('[data-testid="settings-updates"]')).not.toBeNull();
    act(() => {
      window.location.hash = "#/?theme=light";
      window.dispatchEvent(new HashChangeEvent("hashchange"));
    });
    expect(container.querySelector(".gallery")).not.toBeNull();
  });

  it("handles a hash without a query and an empty gallery hash", () => {
    setHash("#/nonexistent");
    const { container } = render(<App />);
    expect(container.querySelector(".gallery")).not.toBeNull();
    expect(findScreen("nonexistent")).toBeUndefined();
    expect(screenHref("01-panel-dashboard", "light")).toBe("#/01-panel-dashboard?theme=light");
    expect(screenHref("01-panel-dashboard")).toBe("#/01-panel-dashboard");
  });
});

describe("shared UI components", () => {
  it("renders optional props and neutral variants", () => {
    const { container } = render(
      <div>
        <AntonMark height={12} />
        <IconButton icon="x" label="Close" />
        <Button variant="danger" size="sm" block>
          Danger
        </Button>
        <Badge>Neutral</Badge>
        <Section title="Section">
          <Card>
            <Row icon="eye" title="Row" />
            <StatusRow icon="key" title="Status" status={<Badge tone="ok">Ok</Badge>} />
            <SecurityLine neutral>Neutral security line</SecurityLine>
            <CodeBlock>code</CodeBlock>
            <Divider />
          </Card>
        </Section>
      </div>,
    );
    expect(container.textContent).toContain("Row");
    expect(container.querySelector(".security-line--neutral")).not.toBeNull();
  });
});

describe("01 dashboard", () => {
  it("toggles computer apps, Safari MCP dialog, and automation check", () => {
    vi.useFakeTimers();
    setHash("#/01-panel-dashboard");
    const { container } = render(<Dashboard />);
    expect(container.querySelector('[data-testid="grant-permissions"]')).not.toBeNull();

    click(container, "toggle-computer-apps");
    expect(container.textContent).toContain("Let Anton-CU operate apps on this Mac.");
    click(container, "toggle-computer-apps");

    click(container, "check-safari-automation");
    click(container, "check-safari-automation");
    expect(container.textContent).toContain("Checking…");
    act(() => {
      vi.advanceTimersByTime(700);
    });
    expect(container.textContent).toContain("Disabled");

    click(container, "open-safari-setup");
    expect(container.querySelector('[data-testid="safari-setup-dialog"]')).not.toBeNull();
    click(container, "copy-safaridriver-enable");
    expect(writeText).toHaveBeenCalledWith("/usr/bin/safaridriver --enable");
    click(container, "close-safari-setup");
    expect(container.querySelector('[data-testid="safari-setup-dialog"]')).toBeNull();

    click(container, "open-safari-setup");
    click(container, "safari-setup-done");
    expect(container.querySelector('[data-testid="restart-safari-dialog"]')).not.toBeNull();
    click(container, "dismiss-restart-safari");
    expect(container.querySelector('[data-testid="restart-safari-dialog"]')).toBeNull();

    click(container, "toggle-safari-mcp");
    expect(container.querySelector('[data-testid="safari-setup-dialog"]')).not.toBeNull();
    click(container, "safari-setup-done");
    click(container, "open-safari");
    expect(container.querySelector('[data-testid="restart-safari-dialog"]')).toBeNull();
    click(container, "toggle-safari-mcp");

    click(container, "open-safari-setup");
    click(container, "safari-setup-done");
    click(container, "check-safari-restart");
    expect(container.querySelector('[data-testid="restart-safari-dialog"]')).toBeNull();
  });

  it("hides the permissions section when both permissions are granted", () => {
    setHash("#/01-panel-dashboard?permissions=granted");
    const { container } = render(<Dashboard />);
    expect(container.querySelector('[data-testid="grant-permissions"]')).toBeNull();
  });
});

describe("02 computer apps", () => {
  it("toggles desktop access", () => {
    setHash("#/02-computer-apps");
    const { container } = render(<ComputerApps />);
    click(container, "toggle-desktop-access");
    expect(container.textContent).toContain("Off");
    click(container, "toggle-desktop-access");
    expect(container.textContent).toContain("On");
  });
});

describe("03 permissions onboarding", () => {
  it.each([
    ["accessibility", "modern"],
    ["screen-recording", "modern"],
    ["screen-recording-on", "modern"],
    ["done", "modern"],
    ["accessibility", "legacy"],
    ["screen-recording", "legacy"],
    ["screen-recording-on", "legacy"],
    ["done", "legacy"],
  ] as const)("renders phase %s and variant %s", (phase, variant) => {
    setHash(`#/03-permissions-onboarding?phase=${phase}&variant=${variant}`);
    const { container } = render(<PermissionsOnboarding />);
    expect(container.querySelector('[data-testid="onboarding-card"]')).not.toBeNull();
    expect(container.querySelector('[data-testid="onboarding-guide"]')).not.toBeNull();
    if (phase === "screen-recording" || phase === "screen-recording-on") {
      expect(container.querySelector('[data-testid="permissions-apply"]')).not.toBeNull();
    }
    if (variant === "legacy" && phase !== "done") {
      expect(container.querySelector('[data-testid="guide-app-drag"]')).not.toBeNull();
    }
    if (variant === "modern" && phase !== "done") {
      expect(container.querySelector('[data-testid="guide-app-choose"]')).not.toBeNull();
    }
  });

  it("handles card steps and guide apply actions", () => {
    setHash("#/03-permissions-onboarding?phase=screen-recording&variant=modern");
    const { container } = render(<PermissionsOnboarding />);
    click(container, "permissions-turned-on");
    expect(container.textContent).toContain("Accessibility granted.");
    click(container, "permissions-finish");
    expect(container.textContent).toContain("Permissions applied.");
    click(container, "permissions-apply");
    expect(container.textContent).toContain("Permissions applied.");
    click(container, "settings-accessibility-toggle");
    click(container, "guide-close");
  });

  it("defaults to the modern variant and screen-recording phase", () => {
    setHash("#/03-permissions-onboarding");
    const { container } = render(<PermissionsOnboarding />);
    expect(container.textContent).toContain("Screen & System Audio Recording");
    expect(container.querySelector('[data-testid="guide-app-choose"]')).not.toBeNull();
  });
});

describe("04 browser bridge", () => {
  it("walks all bridge states and actions", () => {
    vi.useFakeTimers();
    setHash("#/04-browser-bridge");
    const { container } = render(<BrowserBridge />);
    click(container, "choose-edge");
    click(container, "choose-chrome");
    click(container, "copy-safari-setup");
    expect(writeText).toHaveBeenCalled();
    act(() => {
      vi.advanceTimersByTime(1500);
    });
    click(container, "copy-safaridriver-enable");
    expect(writeText).toHaveBeenCalledWith("/usr/bin/safaridriver --enable");
    act(() => {
      vi.advanceTimersByTime(1500);
    });

    click(container, "install-extension");
    expect(container.textContent).toContain("Step 2 of 4");
    click(container, "continue-verification");
    expect(container.textContent).toContain("Installed and connected.");
    click(container, "pin-extension");
    expect(container.textContent).toContain("Pinned to toolbar");
    click(container, "pin-extension");
    click(container, "open-advanced-settings");

    click(container, "bridge-state-failed");
    click(container, "retry-connection");
    expect(container.textContent).toContain("Step 2 of 4");
    click(container, "bridge-state-failed");
    click(container, "reinstall-extension");
    expect(container.textContent).toContain("Install from GitHub Releases");

    click(container, "bridge-state-not-installed");
    click(container, "bridge-state-verifying");
  });
});

describe("05 agent connections", () => {
  it("switches views and handles copy success and failure", async () => {
    setHash("#/05-agent-connections");
    const { container } = render(<AgentConnections />);
    click(container, "agents-none");
    expect(container.textContent).toContain("No supported local agents detected");
    click(container, "rescan-agents");
    expect(container.textContent).toContain("Detected agents");

    click(container, "copy-mcp-command");
    await act(async () => {
      await Promise.resolve();
    });
    expect(container.textContent).toContain("Copied");
    click(container, "copy-mcp-json");
    await act(async () => {
      await Promise.resolve();
    });
    expect(writeText).toHaveBeenCalledTimes(2);

    writeText.mockRejectedValueOnce(new Error("denied"));
    click(container, "copy-mcp-command");
    await act(async () => {
      await Promise.resolve();
    });
    expect(container.textContent).toContain("Could not copy.");
  });
});

describe("06 recording hud", () => {
  it("toggles discard confirmation", () => {
    setHash("#/06-recording-hud");
    const { container } = render(<RecordingHud />);
    expect(container.textContent).toContain("Discard this recording?");
    click(container, "cancel-discard");
    expect(container.textContent).not.toContain("Discard this recording?");
    click(container, "discard-recording");
    expect(container.textContent).toContain("Discard this recording?");
    click(container, "confirm-discard");
    expect(container.textContent).not.toContain("Discard this recording?");
  });
});

describe("07 operation preview", () => {
  it("switches preview states", () => {
    setHash("#/07-operation-preview");
    const { container } = render(<OperationPreview />);
    expect(container.querySelector('[data-testid="preview-paused"]')).not.toBeNull();
    click(container, "preview-state-waiting");
    expect(container.textContent).toContain("Waiting for live frames");
    click(container, "preview-state-unavailable");
    expect(container.textContent).toContain("Preview unavailable");
    click(container, "preview-state-live");
    expect(container.querySelector('[data-testid="preview-window"]')).not.toBeNull();
  });
});

describe("08 settings and 09 security", () => {
  it("shows the language picker when multiple languages are present", () => {
    setHash("#/08-settings-updates?languages=en,fr");
    const { container } = render(<SettingsUpdates />);
    expect(container.querySelector('[data-testid="choose-language"]')).not.toBeNull();
    expect(container.textContent).toContain("English");
    click(container, "toggle-launch-at-login");
    click(container, "toggle-launch-at-login");
    click(container, "choose-language");
  });

  it("parses language variants and falls back for invalid values", () => {
    setHash("#/08-settings-updates?languages=");
    render(<SettingsUpdates />);
    cleanup();
    setHash("#/08-settings-updates?languages=,fr");
    render(<SettingsUpdates />);
    cleanup();
    setHash("#/08-settings-updates?languages=bad-code,other-bad");
    const original = Intl.DisplayNames;
    vi.stubGlobal("Intl", {
      ...Intl,
      DisplayNames: vi.fn(() => {
        throw new Error("unsupported");
      }),
    });
    const { container } = render(<SettingsUpdates />);
    expect(container.textContent).toContain("bad-code");
    vi.stubGlobal("Intl", original);
    vi.unstubAllGlobals();
  });

  it("renders the security screen", () => {
    setHash("#/09-security-local-only");
    const { container } = render(<SecurityLocalOnly />);
    expect(container.textContent).toContain("Security & privacy");
    expect(container.textContent).toContain("Loopback only");
  });
});
