import { useState } from "react";
import { Icon } from "../components/icons";
import {
  Badge,
  Button,
  Card,
  Panel,
  Row,
  Section,
  SecurityLine,
  StatusRow,
  Switch,
} from "../components/ui";

export default function ComputerApps() {
  const [desktopAccess, setDesktopAccess] = useState(true);

  return (
    <Panel
      wide
      testId="computer-apps"
      back={{ label: "Anton-CU", href: "#/01-panel-dashboard" }}
      title="Computer apps"
      subtitle="Let Anton-CU operate apps on this Mac."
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
      <Row
        icon="computer"
        title="Desktop access"
        subtitle="Allow agents to observe and act on this Mac."
        trailing={
          <>
            <Badge tone={desktopAccess ? "ok" : "neutral"}>
              {desktopAccess ? "On" : "Off"}
            </Badge>
            <Switch
              checked={desktopAccess}
              onChange={() => setDesktopAccess((value) => !value)}
              label="Desktop access"
              testId="toggle-desktop-access"
            />
          </>
        }
      />

      <Card>
        <div
          className="card__body inline"
          style={{ alignItems: "flex-start", gap: 8, background: "var(--warning-soft)" }}
        >
          <span style={{ color: "var(--warning)", display: "inline-flex", marginTop: 1 }}>
            <Icon name="alert" size={14} />
          </span>
          <span className="tiny" style={{ color: "var(--text-2)", lineHeight: 1.45 }}>
            Turning this off blocks new computer requests; an operation already in progress
            finishes safely.
          </span>
        </div>
      </Card>

      <Section title="Permissions">
        <Card>
          <StatusRow
            icon="key"
            title="Accessibility"
            subtitle="Click, type, and scroll in app interfaces."
            status={<Badge tone="ok">Granted</Badge>}
            action={
              <Button size="sm" data-testid="open-accessibility-settings">
                Open Settings
              </Button>
            }
            testId="permission-accessibility"
          />
          <StatusRow
            icon="eye"
            title="Screen Recording"
            subtitle="Read the screen to identify where to act."
            status={<Badge tone="warn">Missing</Badge>}
            action={
              <Button size="sm" data-testid="open-screen-recording-settings">
                Open Settings
              </Button>
            }
            testId="permission-screen-recording"
          />
          <StatusRow
            icon="clock"
            title="Input Monitoring"
            subtitle="Only needed by listeners that observe global input."
            status={<Badge tone="neutral">Not required</Badge>}
            testId="permission-input-monitoring"
          />
          <StatusRow
            icon="lock"
            title="Full Disk Access"
            subtitle="Only for Safari automation; one plist key."
            status={<Badge tone="warn">Needs action</Badge>}
            action={
              <Button size="sm" data-testid="open-full-disk-access-settings">
                Open Settings
              </Button>
            }
            testId="permission-full-disk-access"
          />
        </Card>
        <div className="tiny muted" style={{ padding: "5px 8px 8px" }}>
          Not promptable — add Anton-CU in Privacy &amp; Security ▸ Full Disk Access.
        </div>
      </Section>

      <Section title="What this enables">
        <Card>
          <StatusRow
            icon="list"
            title="Observation"
            subtitle="Read app interfaces and window content."
            status={
              <Badge tone="ok">
                <Icon name="check" size={10} />
                Included
              </Badge>
            }
          />
          <StatusRow
            icon="key"
            title="Input"
            subtitle="Click, type, and scroll in apps."
            status={
              <Badge tone="ok">
                <Icon name="check" size={10} />
                Included
              </Badge>
            }
          />
          <StatusRow
            icon="eye"
            title="Screenshots"
            subtitle="See the screen when a task needs it."
            status={
              <Badge tone="ok">
                <Icon name="check" size={10} />
                Included
              </Badge>
            }
          />
          <StatusRow
            icon="record"
            title="Recording"
            subtitle="Capture a session for replay. Off until you start it."
            status={<Badge tone="primary">Opt-in</Badge>}
          />
        </Card>
      </Section>

      <SecurityLine>Screens and app content stay on this Mac.</SecurityLine>
    </Panel>
  );
}
