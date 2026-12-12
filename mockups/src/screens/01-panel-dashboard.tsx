import { useState } from "react";
import { Icon } from "../components/icons";
import {
  AgentRow,
  Badge,
  Button,
  Card,
  IconButton,
  Panel,
  Row,
  SecurityLine,
  Section,
  Switch,
} from "../components/ui";

export default function PanelDashboard() {
  const [computerOn, setComputerOn] = useState(true);
  const [browserOn, setBrowserOn] = useState(false);
  const [safariMcpOn, setSafariMcpOn] = useState(false);
  const [safariAutomation, setSafariAutomation] = useState<
    "not-verified" | "checking" | "disabled" | "enabled"
  >("not-verified");
  const [claudeOn, setClaudeOn] = useState(true);
  const [codexOn, setCodexOn] = useState(false);
  const [geminiOn, setGeminiOn] = useState(false);

  const checkSafariAutomation = () => {
    if (safariAutomation === "checking") return;
    setSafariAutomation("checking");
    window.setTimeout(() => {
      setSafariAutomation((value) => (value === "checking" ? "disabled" : value));
    }, 700);
  };

  const safariAutomationLabel = {
    "not-verified": "Not verified",
    checking: "Checking…",
    disabled: "Disabled",
    enabled: "Enabled",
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
          </>
        }
      />

      <Row
        icon="browser"
        title="Browser bridge"
        subtitle="Presentation only — no connection is started."
        trailing={
          <>
            <Badge tone={browserOn ? "ok" : "neutral"}>
              {browserOn ? "Connected" : "Not set up"}
            </Badge>
            <Switch
              checked={browserOn}
              onChange={() => setBrowserOn((value) => !value)}
              label="Browser bridge"
              testId="toggle-browser-connection"
            />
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
              onChange={() => setSafariMcpOn((value) => !value)}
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
          ? "Added to Claude Code, Codex, Gemini. Enable Safari ▸ Settings ▸ Developer (Allow remote automation)."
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
      </div>
      <div className="tiny muted" style={{ margin: "-6px 8px 8px" }}>
        May briefly open Safari; never enables it.
      </div>

      <Section title="Automatic connection">
        <Card>
          <AgentRow
            name="Claude Code"
            initials="CC"
            tone="claude"
            detail={claudeOn ? "Enabled. Restart your agent to use it." : "Installed on this Mac"}
            connected={claudeOn}
            onToggle={() => setClaudeOn((value) => !value)}
            testId="claude"
          />
          <AgentRow
            name="Codex"
            initials="CX"
            tone="codex"
            detail={codexOn ? "Enabled. Restart your agent to use it." : "Installed on this Mac"}
            connected={codexOn}
            onToggle={() => setCodexOn((value) => !value)}
            testId="codex"
          />
          <AgentRow
            name="Gemini"
            initials="GM"
            tone="gemini"
            detail={geminiOn ? "Enabled. Restart your agent to use it." : "Installed on this Mac"}
            connected={geminiOn}
            onToggle={() => setGeminiOn((value) => !value)}
            testId="gemini"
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
    </Panel>
  );
}
