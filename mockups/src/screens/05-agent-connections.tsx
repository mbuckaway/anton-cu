import { useState } from "react";
import { Icon } from "../components/icons";
import {
  AgentRow,
  Badge,
  Button,
  Card,
  CodeBlock,
  Panel,
  Section,
} from "../components/ui";

type AgentView = "detected" | "none";
type CopyTarget = "command" | "json" | "error";

const commandText =
  "/Applications/AntonCU.app/Contents/MacOS/anton-cu mcp -s user --surface codex";

const jsonConfig =
  '{"mcpServers":{"anton-cu":{"type":"stdio","command":"/Applications/AntonCU.app/Contents/MacOS/anton-cu","args":["mcp","-s","user","--surface","codex"]}}}';

export default function AgentConnections() {
  const [view, setView] = useState<AgentView>("detected");
  const [claudeOn, setClaudeOn] = useState(true);
  const [codexOn, setCodexOn] = useState(false);
  const [geminiOn, setGeminiOn] = useState(false);
  const [kimiOn, setKimiOn] = useState(false);
  const [copied, setCopied] = useState<CopyTarget | null>(null);

  const copy = async (text: string, target: "command" | "json") => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(target);
    } catch {
      setCopied("error");
    }
  };

  return (
    <Panel
      wide
      back={{ label: "Anton-CU", href: "#/01-panel-dashboard" }}
      title="Agent connections"
      subtitle="Give a local agent access to Anton-CU."
      testId="agent-connections"
      footer={
        <>
          <span className="mono">v0.1.0-dev</span>
          <span aria-hidden="true">·</span>
          <span>Up to date</span>
          <span className="panel__footer-spacer" />
          <Button size="sm" data-testid="check-updates-agents">
            <Icon name="refresh" size={12} />
            Check for updates
          </Button>
        </>
      }
    >
      <div
        className="segmented"
        role="group"
        aria-label="Agent detection state"
        style={{ margin: "0 4px 10px" }}
      >
        <button
          type="button"
          aria-pressed={view === "detected"}
          data-testid="agents-detected"
          onClick={() => setView("detected")}
        >
          Detected
        </button>
        <button
          type="button"
          aria-pressed={view === "none"}
          data-testid="agents-none"
          onClick={() => setView("none")}
        >
          None
        </button>
      </div>

      {view === "detected" ? (
        <Section title="Detected agents">
          <Card>
            <AgentRow
              name="Claude Code"
              initials="CC"
              tone="claude"
              detail={
                claudeOn ? "Enabled. Restart your agent to use it." : "Installed on this Mac"
              }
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
              detail={
                geminiOn ? "Enabled. Restart your agent to use it." : "Installed on this Mac"
              }
              connected={geminiOn}
              onToggle={() => setGeminiOn((value) => !value)}
              testId="gemini"
            />
            <AgentRow
              name="Kimi Code"
              initials="KM"
              tone="kimi"
              detail={
                kimiOn
                  ? "Enabled. Start a new session to use it."
                  : "Installed on this Mac — ~/.kimi-code/mcp.json"
              }
              connected={kimiOn}
              onToggle={() => setKimiOn((value) => !value)}
              testId="kimi"
            />
            <div className="row" data-testid="agent-other">
              <div className="agent-logo agent-logo--other" aria-hidden="true">
                AG
              </div>
              <div className="row__text">
                <div className="row__title">Other agent</div>
                <div className="row__sub">Use the MCP setup below for any other MCP client.</div>
              </div>
              <div className="row__trailing">
                <Badge>Not detected</Badge>
              </div>
            </div>
          </Card>
          <div className="tiny muted" style={{ padding: "6px 8px 0" }}>
            After enabling a connection, quit and reopen that AI assistant, then tell it what you
            want to do.
          </div>
        </Section>
      ) : (
        <Card>
          <div
            className="card__body stack"
            style={{ alignItems: "center", textAlign: "center", padding: "24px 16px" }}
          >
            <div className="status-row__icon" style={{ width: 40, height: 40 }}>
              <Icon name="user" size={20} />
            </div>
            <div className="row__title" style={{ justifyContent: "center" }}>
              No supported local agents detected
            </div>
            <div className="row__sub">Install a supported agent, then reopen this panel.</div>
            <Button
              size="sm"
              data-testid="rescan-agents"
              onClick={() => setView("detected")}
            >
              <Icon name="refresh" size={12} />
              Rescan
            </Button>
          </div>
        </Card>
      )}

      <Section title="MCP setup">
        <Card>
          <div className="card__body stack">
            <div className="row__sub" style={{ margin: 0 }}>
              Copy the MCP setup instructions below, send them to your agent, and ask it to
              complete the connection.
            </div>
            <CodeBlock>{`Type: stdio
Command: /Applications/AntonCU.app/Contents/MacOS/anton-cu
Args: mcp -s user --surface codex`}</CodeBlock>
            <CodeBlock>{jsonConfig}</CodeBlock>
            <div className="inline" style={{ flexWrap: "wrap" }}>
              <Button
                size="sm"
                data-testid="copy-mcp-command"
                onClick={() => void copy(commandText, "command")}
              >
                <Icon name="copy" size={12} />
                {copied === "command" ? "Copied" : "Copy command"}
              </Button>
              <Button
                size="sm"
                data-testid="copy-mcp-json"
                onClick={() => void copy(jsonConfig, "json")}
              >
                <Icon name="copy" size={12} />
                {copied === "json" ? "Copied" : "Copy JSON"}
              </Button>
            </div>
            {copied === "error" ? (
              <div className="tiny" style={{ color: "var(--danger)" }}>
                Could not copy. Select the text and copy it manually.
              </div>
            ) : null}
            <div className="tiny muted">
              The MCP front-end talks to the local service over the authenticated local socket. Nothing
              leaves this Mac.
            </div>
          </div>
        </Card>
      </Section>

      <Section title="Kimi Code">
        <Card>
          <div className="card__body stack">
            <div className="row__sub" style={{ margin: 0 }}>
              Kimi Code reads its user-level config at session start. Anton-CU merges one entry into
              the existing <span className="mono">mcpServers</span> object and leaves every other
              server untouched.
            </div>
            <CodeBlock>{`~/.kimi-code/mcp.json
{ "mcpServers": { "safari-mcp": { "command": "/usr/bin/safaridriver", "args": ["--mcp"] } } }`}</CodeBlock>
            <div className="tiny muted">
              No <span className="mono">type</span> and no <span className="mono">transport</span>:
              Kimi infers stdio from <span className="mono">command</span>. Start a new Kimi session,
              or restart it, after the entry is written.
            </div>
          </div>
        </Card>
      </Section>
    </Panel>
  );
}
