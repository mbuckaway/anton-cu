import { Icon } from "../components/icons";
import {
  Badge,
  Card,
  Divider,
  Panel,
  ProposalTag,
  Section,
  StatusRow,
} from "../components/ui";

function CheckBadge() {
  return (
    <Badge tone="ok">
      <Icon name="check" size={10} />
      Yes
    </Badge>
  );
}

export default function SecurityLocalOnly() {
  return (
    <Panel
      testId="security-local-only"
      wide
      back={{ label: "Anton-CU", href: "#/01-panel-dashboard" }}
      title="Security & privacy"
      subtitle="Local only by design."
    >
      <div className="inline tiny muted" style={{ padding: "0 8px 2px" }}>
        <ProposalTag />
        <span>Design proposal — the original UI has no equivalent security view.</span>
      </div>

      <Section title="Local-only posture">
        <Card>
          <div className="card__body">
            <div className="inline" style={{ alignItems: "flex-start", gap: 11 }}>
              <div
                className="row__icon"
                style={{
                  width: 40,
                  height: 40,
                  background: "var(--positive-soft)",
                  color: "var(--positive)",
                }}
                aria-hidden="true"
              >
                <Icon name="shield-check" size={22} />
              </div>
              <div>
                <div className="row__title" style={{ fontSize: 15 }}>
                  All local
                </div>
                <div className="row__sub">
                  Nothing about you, this Mac, your apps, or your actions leaves this machine.
                </div>
              </div>
            </div>
          </div>
          <Divider />
          <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 4, padding: 4 }}>
            <div>
              <StatusRow
                icon="eye"
                title="No telemetry"
                status={<CheckBadge />}
                testId="security-row-telemetry"
              />
            </div>
            <div>
              <StatusRow
                icon="globe"
                title="No cloud services"
                status={<CheckBadge />}
                testId="security-row-cloud"
              />
            </div>
            <div>
              <StatusRow
                icon="plug"
                title="Loopback only"
                status={<CheckBadge />}
                testId="security-row-loopback"
              />
            </div>
            <div>
              <StatusRow
                icon="lock"
                title="No remote clients"
                status={<CheckBadge />}
                testId="security-row-remote"
              />
            </div>
            <div style={{ gridColumn: "1 / -1" }}>
              <StatusRow
                icon="record"
                title="Recording is opt-in"
                status={<CheckBadge />}
                testId="security-row-recording"
              />
            </div>
          </div>
        </Card>
      </Section>

      <Section title="Permissions">
        <Card>
          <StatusRow
            icon="check-circle"
            title="Accessibility"
            subtitle="App interfaces, input, and observation."
            status={<Badge tone="ok">Granted</Badge>}
            testId="permission-accessibility"
          />
          <StatusRow
            icon="eye"
            title="Screen Recording"
            subtitle="Screen and window capture."
            status={<Badge tone="warn">Missing</Badge>}
            testId="permission-screen-recording"
          />
          <StatusRow
            icon="computer"
            title="Input Monitoring"
            subtitle="Not needed by the core tool path."
            status={<Badge tone="neutral">Not required</Badge>}
            testId="permission-input-monitoring"
          />
          <StatusRow
            icon="lock"
            title="Full Disk Access"
            subtitle="Only for Safari automation; the service writes one plist key."
            status={<Badge tone="warn">Needs action</Badge>}
            testId="permission-full-disk-access"
          />
        </Card>
      </Section>

      <Section title="Browser bridge">
        <Card>
          <StatusRow
            icon="plug"
            title="Loopback only"
            subtitle="No wildcard bind and no LAN mode."
            status={<CheckBadge />}
            testId="bridge-loopback"
          />
          <StatusRow
            icon="key"
            title="Per-install token"
            subtitle="Stored 0600 and required for every local request."
            status={<CheckBadge />}
            testId="bridge-token"
          />
          <StatusRow
            icon="globe"
            title="No cloud side panel"
            subtitle="The extension and daemon exchange local messages only."
            status={<CheckBadge />}
            testId="bridge-cloud"
          />
        </Card>
      </Section>
    </Panel>
  );
}
