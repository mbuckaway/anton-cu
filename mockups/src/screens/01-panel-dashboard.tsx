import { useState } from "react";
import { Icon } from "../components/icons";
import {
  AgentRow,
  Badge,
  Button,
  Card,
  Dialog,
  IconButton,
  Panel,
  Row,
  SecurityLine,
  Section,
  Switch,
} from "../components/ui";

function readPermissionsMissing(): boolean {
  const raw = window.location.hash.replace(/^#\/?/, "");
  const [, query] = raw.split("?");
  return new URLSearchParams(query ?? "").get("permissions") !== "granted";
}

export default function PanelDashboard() {
  const permissionsMissing = readPermissionsMissing();
  const [computerOn, setComputerOn] = useState(true);
  const [safariMcpOn, setSafariMcpOn] = useState(false);
  const [safariSetupDialog, setSafariSetupDialog] = useState(false);
  const [restartDialog, setRestartDialog] = useState(false);
  const [safariDriverCopied, setSafariDriverCopied] = useState(false);
  const [safariAutomation, setSafariAutomation] = useState<
    "not-verified" | "checking" | "disabled" | "enabled" | "unknown"
  >("not-verified");
  const [claudeOn] = useState(true);
  const [codexOn] = useState(false);
  const [geminiOn] = useState(false);
  const [kimiOn] = useState(false);

  const checkSafariAutomation = () => {
    if (safariAutomation === "checking") return;
    setSafariAutomation("checking");
    window.setTimeout(() => {
      setSafariAutomation((value) => (value === "checking" ? "disabled" : value));
    }, 700);
  };

  const copySafariDriverEnable = () => {
    void navigator.clipboard?.writeText("/usr/bin/safaridriver --enable");
    setSafariDriverCopied(true);
    window.setTimeout(() => setSafariDriverCopied(false), 1500);
  };

  const safariAutomationLabel = {
    "not-verified": "Not verified",
    checking: "Checking…",
    disabled: "Disabled",
    enabled: "Enabled",
    unknown: "Unknown",
  }[safariAutomation];
  const safariAutomationTone =
    safariAutomation === "enabled"
      ? "ok"
      : safariAutomation === "disabled"
        ? "warn"
        : safariAutomation === "checking"
          ? "primary"
          : "neutral";

  return (
    <Panel
      testId="panel-dashboard"
      title="Anton-CU"
      subtitle="Local desktop control"
      actions={
        <>
          <IconButton icon="gear" label="Settings" data-testid="open-settings" />
        </>
      }
      footer={
        <>
          <span className="mono">v0.1.0-dev</span>
          <span aria-hidden="true">·</span>
          <span>Up to date</span>
          <span className="panel__footer-spacer" />
          <Button size="sm" data-testid="check-updates">
            <Icon name="refresh" size={12} />
            Check for updates
          </Button>
          <Button size="sm" data-testid="quit" style={{ paddingInline: 6 }}>
            Quit Anton-CU
          </Button>
        </>
      }
    >
      <SecurityLine>Local only — nothing leaves this Mac</SecurityLine>

      <Row
        icon="computer"
        title="Computer apps"
        subtitle="Let Anton-CU operate apps on this Mac."
        trailing={
          <>
            <Badge tone={computerOn ? "ok" : "neutral"}>{computerOn ? "On" : "Off"}</Badge>
            <Switch
              checked={computerOn}
              onChange={() => setComputerOn((value) => !value)}
              label="Computer apps"
              testId="toggle-computer-apps"
            />
            <a
              className="icon-btn"
              href="#/02-computer-apps"
              aria-label="Open Computer apps"
              title="Open Computer apps"
              style={{ textDecoration: "none" }}
              data-testid="open-computer-apps"
            >
              <Icon name="chevron-right" size={15} />
            </a>
          </>
        }
      />

      <Row
        icon="browser"
        title="Browser bridge"
        subtitle="Presentation only — no connection is started."
        trailing={
          <>
            <Badge tone="neutral" testId="toggle-browser-connection">
              Not set up
            </Badge>
            <a
              className="icon-btn"
              href="#/04-browser-bridge"
              aria-label="Open Browser bridge"
              title="Open Browser bridge"
              style={{ textDecoration: "none" }}
              data-testid="open-browser-bridge"
            >
              <Icon name="chevron-right" size={15} />
            </a>
          </>
        }
      />

      <Row
        icon="globe"
        title="Use Safari MCP"
        subtitle="Configure Safari MCP for the agents below."
        trailing={
          <>
            <Badge tone={safariMcpOn ? "ok" : "neutral"}>{safariMcpOn ? "On" : "Off"}</Badge>
            <Switch
              checked={safariMcpOn}
              onChange={() => {
                setSafariMcpOn((value) => {
                  const next = !value;
                  if (next) setSafariSetupDialog(true);
                  return next;
                });
              }}
              label="Use Safari MCP"
              testId="toggle-safari-mcp"
            />
          </>
        }
      />
      <div
        className="tiny muted"
        data-testid="safari-mcp-status"
        style={{ margin: "-2px 8px 8px" }}
      >
        {safariMcpOn
          ? "Added to Claude Code, Codex, Gemini and Kimi Code. Safari automation is enabled in Safari Settings; restart Safari when prompted."
          : "Off — no agent configuration is written."}
      </div>
      <div
        className="inline"
        data-testid="safari-automation-status"
        style={{ margin: "-4px 8px 8px", gap: 8, flexWrap: "wrap" }}
      >
        <span className="tiny muted">Safari automation:</span>
        <Badge tone={safariAutomationTone}>{safariAutomationLabel}</Badge>
        <Button
          size="sm"
          data-testid="check-safari-automation"
          onClick={checkSafariAutomation}
          disabled={safariAutomation === "checking"}
        >
          <Icon name="refresh" size={12} />
          {safariAutomation === "checking" ? "Checking…" : "Check status"}
        </Button>
        <Button size="sm" data-testid="open-safari-setup" onClick={() => setSafariSetupDialog(true)}>
          Set up
        </Button>
      </div>
      <div className="tiny muted" style={{ margin: "-6px 8px 8px" }}>
        Safari automation is enabled in Safari Settings; no extra permission is needed.
      </div>

      <Section title="Automatic connection">
        <Card>
          <AgentRow
            name="Claude Code"
            initials="CC"
            tone="claude"
            detail={claudeOn ? "Enabled. Restart your agent to use it." : "Installed on this Mac"}
            connected={claudeOn}
            testId="claude"
          />
          <AgentRow
            name="Codex"
            initials="CX"
            tone="codex"
            detail={codexOn ? "Enabled. Restart your agent to use it." : "Installed on this Mac"}
            connected={codexOn}
            testId="codex"
          />
          <AgentRow
            name="Gemini"
            initials="GM"
            tone="gemini"
            detail={geminiOn ? "Enabled. Restart your agent to use it." : "Installed on this Mac"}
            connected={geminiOn}
            testId="gemini"
          />
          <AgentRow
            name="Kimi Code"
            initials="KM"
            tone="kimi"
            detail={
              kimiOn ? "Enabled. Start a new session to use it." : "Installed on this Mac"
            }
            connected={kimiOn}
            testId="kimi"
          />
        </Card>
        <div className="inline" style={{ padding: "8px 8px 0", justifyContent: "space-between" }}>
          <span className="tiny muted">Send the MCP setup instructions to another agent.</span>
          <a
            className="tiny"
            href="#/05-agent-connections"
            style={{ color: "var(--primary)", fontWeight: 650, textDecoration: "none" }}
            data-testid="open-agent-connections"
          >
            Set up
          </a>
        </div>
      </Section>

      {permissionsMissing ? (
        <Section title="Permissions">
          <Card>
            <div className="card__body stack">
              <div className="inline" style={{ justifyContent: "space-between" }}>
                <div>
                  <div className="row__title">
                    <Icon name="alert" size={14} />
                    Permissions required
                  </div>
                  <div className="row__sub">Screen Recording is missing. Accessibility is granted.</div>
                </div>
                <Button variant="primary" size="sm" data-testid="grant-permissions">
                  Grant permissions
                </Button>
              </div>
              <div className="inline tiny muted">
                <Icon name="eye" size={12} />
                Screen capture stays on this Mac.
              </div>
            </div>
          </Card>
        </Section>
      ) : null}

      {safariSetupDialog ? (
        <Dialog
          title="Enable Safari automation"
          testId="safari-setup-dialog"
          onClose={() => setSafariSetupDialog(false)}
          footer={
            <>
              <Button size="sm" data-testid="close-safari-setup" onClick={() => setSafariSetupDialog(false)}>
                Close
              </Button>
              <Button
                size="sm"
                variant="primary"
                data-testid="safari-setup-done"
                onClick={() => {
                  setSafariSetupDialog(false);
                  setRestartDialog(true);
                }}
              >
                I&apos;ve enabled it
              </Button>
            </>
          }
        >
          <p style={{ margin: 0 }}>
            Safari MCP needs no extra permission. Enable Safari automation in Safari:
          </p>
          <ol className="setup-steps" data-testid="safari-automation-steps">
            <li>
              Open <strong>Settings ▸ Advanced</strong> and turn on{" "}
              <strong>Show features for web developers</strong>.
            </li>
            <li>
              Open <strong>Settings ▸ Developer</strong> and turn on{" "}
              <strong>Allow remote automation and external agents</strong>.
            </li>
            <li>
              Quit Safari fully (<strong>Cmd+Q</strong>) and reopen it once after enabling.
            </li>
          </ol>
          <div className="inline" style={{ marginTop: 10 }}>
            <Button size="sm" data-testid="open-safari-settings">
              <Icon name="external" size={12} />
              Open Safari Settings
            </Button>
          </div>
          <div className="tiny muted" data-testid="safari-driver-optional" style={{ marginTop: 10 }}>
            Optional: if Safari&apos;s checkbox doesn&apos;t stick, paste{" "}
            <code className="mono">/usr/bin/safaridriver --enable</code> into Terminal and enter your
            administrator password. Anton-CU never opens Terminal for you.
            <div className="inline" style={{ marginTop: 6 }}>
              <Button
                size="sm"
                data-testid="copy-safaridriver-enable"
                onClick={copySafariDriverEnable}
              >
                <Icon name="copy" size={12} />
                {safariDriverCopied ? "Copied" : "Copy command"}
              </Button>
            </div>
          </div>
        </Dialog>
      ) : null}

      {restartDialog ? (
        <Dialog
          title="Restart Safari to finish enabling Safari automation"
          testId="restart-safari-dialog"
          onClose={() => setRestartDialog(false)}
          footer={
            <>
              <Button size="sm" data-testid="dismiss-restart-safari" onClick={() => setRestartDialog(false)}>
                Later
              </Button>
              <Button
                size="sm"
                variant="primary"
                data-testid="check-safari-restart"
                onClick={() => {
                  setRestartDialog(false);
                  setSafariAutomation("not-verified");
                }}
              >
                Check Again
              </Button>
            </>
          }
        >
          <p style={{ margin: 0 }}>
            Safari only reads the new setting when it starts. In Safari, choose Safari ▸ Quit
            Safari (⌘Q), then open Safari again.
          </p>
          <div className="inline" style={{ marginTop: 10 }}>
            <Button
              variant="ghost"
              size="sm"
              data-testid="open-safari"
              onClick={() => setRestartDialog(false)}
            >
              <Icon name="external" size={12} />
              Open Safari
            </Button>
          </div>
        </Dialog>
      ) : null}
    </Panel>
  );
}
