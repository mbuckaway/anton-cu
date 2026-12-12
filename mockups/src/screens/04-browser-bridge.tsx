import { useState } from "react";
import { Icon } from "../components/icons";
import {
  Badge,
  Button,
  Card,
  Panel,
  Section,
  SecurityLine,
  StatusRow,
} from "../components/ui";

type BridgeState = "not-installed" | "verifying" | "connected" | "failed";
type BrowserChoice = "chrome" | "edge";

export default function BrowserBridge() {
  const [state, setState] = useState<BridgeState>("not-installed");
  const [browser, setBrowser] = useState<BrowserChoice>("chrome");
  const [pinned, setPinned] = useState(false);
  const [copied, setCopied] = useState(false);

  const copySafariSetup = () => {
    const steps = [
      "1. Safari ▸ Settings ▸ Advanced ▸ turn on Show features for web developers.",
      "2. Safari ▸ Settings ▸ Developer ▸ turn on Allow remote automation and external agents.",
      "3. Point your MCP client at /usr/bin/safaridriver --mcp (e.g. claude mcp add safari-mcp -- /usr/bin/safaridriver --mcp).",
      "4. Quit Safari fully (Cmd+Q) and reopen it once after enabling.",
    ].join("\n");
    void navigator.clipboard?.writeText(steps);
    setCopied(true);
    window.setTimeout(() => setCopied(false), 1500);
  };

  const openAdvancedSettings = () => {
    document.getElementById("bridge-advanced")?.scrollIntoView({ block: "nearest" });
  };

  return (
    <Panel
      wide
      back={{ label: "Anton-CU", href: "#/01-panel-dashboard" }}
      title="Browser bridge"
      subtitle="Optional. Loopback and authenticated."
      testId="browser-bridge"
      footer={
        <>
          <span className="mono">v0.1.0-dev</span>
          <span aria-hidden="true">·</span>
          <span>Up to date</span>
          <span className="panel__footer-spacer" />
          <Button size="sm" data-testid="check-updates-browser">
            <Icon name="refresh" size={12} />
            Check for updates
          </Button>
        </>
      }
    >
      <div
        className="segmented"
        role="group"
        aria-label="Browser bridge state"
        style={{ margin: "0 4px 10px", flexWrap: "wrap" }}
      >
        <button
          type="button"
          aria-pressed={state === "not-installed"}
          data-testid="bridge-state-not-installed"
          onClick={() => setState("not-installed")}
        >
          Not installed
        </button>
        <button
          type="button"
          aria-pressed={state === "verifying"}
          data-testid="bridge-state-verifying"
          onClick={() => setState("verifying")}
        >
          Verifying
        </button>
        <button
          type="button"
          aria-pressed={state === "connected"}
          data-testid="bridge-state-connected"
          onClick={() => setState("connected")}
        >
          Connected
        </button>
        <button
          type="button"
          aria-pressed={state === "failed"}
          data-testid="bridge-state-failed"
          onClick={() => setState("failed")}
        >
          Failed
        </button>
      </div>

      {state === "not-installed" ? (
        <div className="stack" style={{ padding: "0 4px" }}>
          <p className="muted" style={{ margin: 0, fontSize: 12 }}>
            Connect to let your local agent control your browser.
          </p>
          <div className="grid-2">
            <Button
              variant={browser === "chrome" ? "primary" : "default"}
              aria-pressed={browser === "chrome"}
              data-testid="choose-chrome"
              onClick={() => setBrowser("chrome")}
            >
              <Icon name="browser" size={14} />
              Chrome
            </Button>
            <Button
              variant={browser === "edge" ? "primary" : "default"}
              aria-pressed={browser === "edge"}
              data-testid="choose-edge"
              onClick={() => setBrowser("edge")}
            >
              <Icon name="browser" size={14} />
              Microsoft Edge
            </Button>
          </div>
          <Button
            variant="primary"
            block
            data-testid="install-extension"
            onClick={() => setState("verifying")}
          >
            <Icon name="download" size={14} />
            Install from GitHub Releases
          </Button>
          <div className="tiny muted">
            The installer verifies SHA256SUMS and the release signature. No store, no CDN, no
            background auto-update.
          </div>
          <div data-testid="safari-support" style={{ marginTop: 4 }}>
            <Card>
              <div className="card__body stack">
                <div className="inline" style={{ justifyContent: "space-between" }}>
                  <div className="inline">
                    <div className="row__icon" aria-hidden="true">
                      <Icon name="browser" size={16} />
                    </div>
                    <div>
                      <div className="row__title">Safari</div>
                      <div className="row__sub">Apple&apos;s Safari MCP server</div>
                    </div>
                  </div>
                  <Badge tone="warn">Setup required</Badge>
                </div>
                <div className="tiny muted">
                  Safari 27+ is supported by Apple&apos;s Safari MCP server. Anton-CU does not wrap
                  or bundle it — this is a pointer only.
                </div>
                <ol className="setup-steps" data-testid="safari-setup-steps">
                  <li>
                    In Safari, open <strong>Settings ▸ Advanced</strong> and turn on{" "}
                    <strong>Show features for web developers</strong>.
                  </li>
                  <li>
                    Open <strong>Settings ▸ Developer</strong> and turn on{" "}
                    <strong>Allow remote automation and external agents</strong>.
                  </li>
                  <li>
                    Point your MCP client at{" "}
                    <code className="mono">/usr/bin/safaridriver --mcp</code> (e.g.{" "}
                    <code className="mono">
                      claude mcp add safari-mcp -- /usr/bin/safaridriver --mcp
                    </code>
                    ).
                  </li>
                  <li>
                    Quit Safari fully (<strong>Cmd+Q</strong>) and reopen it once after enabling.
                  </li>
                </ol>
                <div className="tiny muted">
                  Runs in an isolated automation window. It does not access your logged-in tabs,
                  saved passwords, or normal-session cookies.
                </div>
                <Button size="sm" data-testid="copy-safari-setup" onClick={copySafariSetup}>
                  <Icon name="copy" size={12} />
                  {copied ? "Copied" : "Copy setup steps"}
                </Button>
              </div>
            </Card>
          </div>
        </div>
      ) : null}

      {state === "verifying" ? (
        <div className="stack" style={{ padding: "0 4px" }}>
          <div className="inline" style={{ justifyContent: "space-between" }}>
            <span className="tiny muted">Step 2 of 4</span>
            <Badge tone="primary">In progress</Badge>
          </div>
          <div
            role="progressbar"
            aria-label="Installation progress"
            aria-valuemin={0}
            aria-valuemax={4}
            aria-valuenow={2}
            style={{
              height: 6,
              borderRadius: "var(--radius-full)",
              background: "var(--fill-2)",
              overflow: "hidden",
            }}
          >
            <div
              style={{ width: "50%", height: "100%", background: "var(--primary)" }}
            />
          </div>
          <Card>
            <StatusRow
              icon="download"
              title="Download and verify"
              subtitle="SHA256SUMS and the release signature match."
              status={<Badge tone="ok">Done</Badge>}
            />
            <StatusRow
              icon="package"
              title="Load the unpacked extension"
              subtitle="Drives the browser's own extensions page."
              status={<Badge tone="primary">Current</Badge>}
            />
            <StatusRow
              icon="plug"
              title="Check the local service"
              subtitle="Polls the bridge status endpoint."
              status={<Badge>Pending</Badge>}
            />
            <StatusRow
              icon="shield-check"
              title="Cross-check the browser profile"
              subtitle="Confirms the installed-extension record."
              status={<Badge>Pending</Badge>}
            />
          </Card>
          <Button
            variant="primary"
            block
            data-testid="continue-verification"
            onClick={() => setState("connected")}
          >
            Continue
          </Button>
        </div>
      ) : null}

      {state === "connected" ? (
        <div className="stack" style={{ padding: "0 4px" }}>
          <Card>
            <StatusRow
              icon="package"
              title="Extension"
              subtitle="v0.1.0"
              status={<Badge tone="ok">Connected</Badge>}
            />
            <StatusRow
              icon="plug"
              title="Local service"
              subtitle="127.0.0.1:10086"
              status={<Badge tone="ok">Running</Badge>}
            />
            <StatusRow
              icon="key"
              title="Authentication"
              subtitle="Per-install token"
              status={<Badge tone="ok">Active</Badge>}
            />
          </Card>
          <div
            className="inline"
            style={{ justifyContent: "space-between", flexWrap: "wrap", gap: 8 }}
          >
            <span
              className="inline tiny"
              style={{ color: "var(--positive)", fontWeight: 650 }}
            >
              <Icon name="check-circle" size={13} />
              Installed and connected.
            </span>
            <div className="inline">
              <Button
                size="sm"
                aria-pressed={pinned}
                data-testid="pin-extension"
                onClick={() => setPinned((value) => !value)}
              >
                <Icon name="pin" size={12} />
                {pinned ? "Pinned to toolbar" : "Pin to toolbar"}
              </Button>
              <Button
                size="sm"
                data-testid="reinstall-extension"
                onClick={() => {
                  setPinned(false);
                  setState("not-installed");
                }}
              >
                Reinstall
              </Button>
            </div>
          </div>
        </div>
      ) : null}

      {state === "failed" ? (
        <div style={{ padding: "0 4px" }}>
          <Card>
            <div className="card__body stack">
              <div className="inline">
                <div
                  className="row__icon"
                  style={{
                    width: 32,
                    height: 32,
                    background: "var(--danger-soft)",
                    color: "var(--danger)",
                  }}
                >
                  <Icon name="alert" size={16} />
                </div>
                <div>
                  <div className="row__title">Could not connect</div>
                  <div className="row__sub">
                    Make sure the extension is enabled, then try again.
                  </div>
                </div>
              </div>
              <div className="inline" style={{ flexWrap: "wrap" }}>
                <Button
                  variant="primary"
                  size="sm"
                  data-testid="retry-connection"
                  onClick={() => setState("verifying")}
                >
                  Retry
                </Button>
                <Button
                  size="sm"
                  data-testid="open-advanced-settings"
                  onClick={openAdvancedSettings}
                >
                  Open advanced settings
                </Button>
              </div>
            </div>
          </Card>
        </div>
      ) : null}

      <div id="bridge-advanced">
        <Section title="Advanced">
          <Card>
            <div className="card__body stack">
              <label className="row__title" htmlFor="local-service-address-input">
                Local service address
              </label>
              <input
                id="local-service-address-input"
                data-testid="local-service-address"
                className="mono"
                readOnly
                value="ws://127.0.0.1:10086/ws"
                aria-describedby="local-service-help"
                style={{
                  width: "100%",
                  padding: "6px 8px",
                  border: "1px solid var(--separator)",
                  borderRadius: "var(--radius-sm)",
                  background: "var(--fill-1)",
                  color: "var(--text-2)",
                  fontSize: 11,
                }}
              />
              <div id="local-service-help" className="tiny muted">
                Loopback only. Authentication is required; there is no wildcard-bind option.
              </div>
            </div>
          </Card>
        </Section>
      </div>

      <div style={{ marginTop: 14 }}>
        <SecurityLine>Loopback only · Per-install token · No cloud side panel</SecurityLine>
      </div>
    </Panel>
  );
}
