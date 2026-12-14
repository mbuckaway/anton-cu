import { useState } from "react";
import { Icon } from "../components/icons";
import {
  Button,
  Card,
  Panel,
  ProposalTag,
  Row,
  Section,
  Switch,
} from "../components/ui";

function readLanguages(): string[] {
  const raw = window.location.hash.replace(/^#\/?/, "");
  const [, query] = raw.split("?");
  const value = new URLSearchParams(query ?? "").get("languages");
  if (!value) return ["en"];
  const languages = value
    .split(",")
    .map((code) => code.trim())
    .filter(Boolean);
  return languages.length > 0 ? languages : ["en"];
}

function languageLabel(code: string): string {
  try {
    return new Intl.DisplayNames(["en"], { type: "language" }).of(code) ?? code;
  } catch {
    return code;
  }
}

export default function SettingsUpdates() {
  const [launchAtLogin, setLaunchAtLogin] = useState(true);
  const languages = readLanguages();

  return (
    <Panel
      testId="settings-updates"
      wide
      back={{ label: "Anton-CU", href: "#/01-panel-dashboard" }}
      title="Settings & About"
      subtitle="Anton-CU 0.1.0-dev"
    >
      <div className="inline tiny muted" style={{ padding: "0 8px 2px" }}>
        <ProposalTag />
        <span>Design proposal — settings and update states are consolidated here.</span>
      </div>

      <Section title="General">
        <Card>
          <Row
            icon="computer"
            title="Launch at login"
            subtitle="Start the menu-bar app when you sign in."
            trailing={
              <Switch
                checked={launchAtLogin}
                onChange={() => setLaunchAtLogin((value) => !value)}
                label="Launch at login"
                testId="toggle-launch-at-login"
              />
            }
          />
          <Row
            icon="shield"
            title="Menu-bar icon"
            subtitle="Status item shown in the menu bar."
            trailing={
              <>
                <span className="tiny muted">Shield</span>
                <Button size="sm" data-testid="choose-menu-bar-icon">
                  Choose
                </Button>
              </>
            }
          />
          {languages.length > 1 ? (
            <Row
              icon="globe"
              title="Language"
              subtitle="Language used by Anton-CU. Appears when more than one language is available."
              trailing={
                <>
                  <span className="tiny muted">{languageLabel(languages[0])}</span>
                  <Button size="sm" data-testid="choose-language">
                    Choose
                  </Button>
                </>
              }
            />
          ) : null}
        </Card>
      </Section>

      <Section title="Updates">
        <Card>
          <div className="card__body stack">
            <p className="tiny muted" style={{ margin: 0 }}>
              Anton-CU never checks in the background. Downloads happen only when you ask.
            </p>
            <div className="inline" style={{ justifyContent: "space-between" }}>
              <div>
                <div className="row__title">Software update</div>
                <div className="row__sub" data-testid="update-state">
                  Up to date · v0.1.0-dev
                </div>
              </div>
              <Button variant="primary" size="sm" data-testid="settings-check-updates">
                <Icon name="refresh" size={12} />
                Check for updates
              </Button>
            </div>
            <div className="tiny muted">
              Release assets are verified against SHA256SUMS and the release signature.
            </div>
          </div>
        </Card>
      </Section>

      <Section title="Privacy">
        <Card>
          <Row
            icon="eye"
            title="Telemetry"
            subtitle="No analytics, crash reporting, or usage data."
            testId="privacy-telemetry"
            trailing={<span className="tiny muted">None, by design</span>}
          />
          <Row
            icon="globe"
            title="Cloud services"
            subtitle="No accounts, gateways, or hosted relays."
            testId="privacy-cloud"
            trailing={<span className="tiny muted">None</span>}
          />
          <Row
            icon="plug"
            title="Network listeners"
            subtitle="No wildcard bind and no LAN discovery."
            testId="privacy-loopback"
            trailing={<span className="tiny muted">Loopback only</span>}
          />
          <Row
            icon="shield-check"
            title="Security & privacy"
            subtitle="Local-only posture, permissions and bridge authentication."
            trailing={
              <a
                className="icon-btn"
                href="#/09-security-local-only"
                aria-label="Open Security & privacy"
                title="Open Security & privacy"
                style={{ textDecoration: "none" }}
                data-testid="open-security"
              >
                <Icon name="chevron-right" size={15} />
              </a>
            }
          />
        </Card>
      </Section>

      <Section title="About">
        <Card>
          <div
            className="card__body inline tiny muted"
            style={{ justifyContent: "space-between", alignItems: "center" }}
            data-testid="provenance-row"
          >
            <span className="inline" style={{ gap: 6 }}>
              <Icon name="list" size={13} />
              Provenance: original 0.7.6 study
            </span>
            <span className="mono">v0.1.0-dev · MIT · local</span>
          </div>
        </Card>
      </Section>
    </Panel>
  );
}
