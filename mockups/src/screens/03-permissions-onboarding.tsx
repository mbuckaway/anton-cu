import { useState } from "react";
import { Icon } from "../components/icons";
import {
  Badge,
  Button,
  Card,
  IconButton,
  StatusRow,
  Switch,
} from "../components/ui";

type Step = "idle" | "checked" | "applied";

export default function PermissionsOnboarding() {
  const [cardOpen, setCardOpen] = useState(true);
  const [step, setStep] = useState<Step>("idle");
  const [accessibilityOn, setAccessibilityOn] = useState(true);

  return (
    <div
      style={{
        position: "absolute",
        inset: 0,
        paddingTop: 70,
        display: "flex",
        gap: 24,
        justifyContent: "center",
        alignItems: "flex-start",
      }}
    >
      {cardOpen ? (
        <div style={{ width: 430 }}>
          <div
            className="onboarding-card"
            data-testid="onboarding-card"
            style={{ position: "relative", top: 0, left: 0, translate: "none" }}
          >
            <div className="inline" style={{ alignItems: "flex-start", justifyContent: "space-between" }}>
              <div>
                <h2 className="onboarding-card__title">Enable Anton-CU Computer Use</h2>
                <p className="onboarding-card__sub">
                  Your AI assistant operates your Mac in the background — only when you start a
                  task.
                </p>
              </div>
              <IconButton
                icon="x"
                label="Close"
                data-testid="close-onboarding"
                onClick={() => setCardOpen(false)}
              />
            </div>

            <Card>
              <StatusRow
                icon="key"
                title="Accessibility"
                subtitle="Access app interfaces to click, type, and scroll"
                status={<Badge tone="ok">Granted</Badge>}
                testId="onboarding-permission-accessibility"
              />
              <StatusRow
                icon="eye"
                title="Screen Recording"
                subtitle="Read the screen to identify where to act"
                status={<Badge tone="warn">Needs action</Badge>}
                testId="onboarding-permission-screen-recording"
              />
              <StatusRow
                icon="lock"
                title="Full Disk Access"
                subtitle="Only needed to turn on Safari automation"
                status={<Badge tone="neutral">Optional</Badge>}
                testId="onboarding-permission-full-disk-access"
              />
            </Card>

            <p className="tiny muted" style={{ margin: "8px 2px 0" }}>
              Turning on Screen Recording may require relaunching Anton-CU. Full Disk Access cannot be
              prompted: add Anton-CU in System Settings ▸ Privacy &amp; Security ▸ Full Disk Access,
              and it is only needed for Safari automation.
            </p>

            <div className="inline" style={{ gap: 8, marginTop: 14, alignItems: "flex-end" }}>
              <div className="stack stack--sm" style={{ flex: 1 }}>
                <span className="tiny muted">Step 1</span>
                <Button block data-testid="permissions-turned-on" onClick={() => setStep("checked")}>
                  I&apos;ve turned it on
                </Button>
              </div>
              <div className="stack stack--sm" style={{ flex: 1 }}>
                <span className="tiny muted">Step 2</span>
                <Button
                  block
                  variant="primary"
                  data-testid="permissions-finish"
                  onClick={() => setStep("applied")}
                >
                  Finish &amp; apply
                </Button>
              </div>
            </div>

            {step !== "idle" ? (
              <div
                className="inline tiny"
                style={{ marginTop: 10, color: "var(--positive)", alignItems: "flex-start" }}
              >
                <Icon name="check-circle" size={13} />
                <span>
                  {step === "checked"
                    ? "Accessibility granted. If Screen Recording still needs action, enable it, then finish."
                    : "Permissions applied. Anton-CU can now operate apps on this Mac."}
                </span>
              </div>
            ) : null}
          </div>
          <p className="tiny muted" style={{ textAlign: "center", margin: "10px 0 0" }}>
            Card — the onboarding prompt explains the benefit and advances through two steps.
          </p>
        </div>
      ) : null}

      <div style={{ width: 430 }}>
        <div
          className="onboarding-card"
          data-testid="onboarding-guide"
          style={{ position: "relative", top: 0, left: 0, translate: "none" }}
        >
          <div className="settings-pane">
            <div className="settings-pane__titlebar">
              <Icon name="gear" size={13} />
              System Settings · Privacy &amp; Security · Accessibility
            </div>
            <div className="settings-pane__row">
              <div
                aria-hidden="true"
                style={{
                  width: 26,
                  height: 26,
                  flex: "none",
                  borderRadius: 7,
                  background:
                    "linear-gradient(150deg, var(--primary), color-mix(in srgb, var(--primary) 55%, #0b3b30))",
                  color: "var(--primary-contrast)",
                  display: "grid",
                  placeItems: "center",
                  fontSize: 12,
                  fontWeight: 800,
                }}
              >
                A
              </div>
              <div className="row__text">
                <div className="row__title">Anton-CU</div>
              </div>
              <Switch
                checked={accessibilityOn}
                onChange={() => setAccessibilityOn((value) => !value)}
                label="Allow Anton-CU in Accessibility"
                testId="settings-accessibility-toggle"
              />
            </div>
            <div className="settings-pane__row" style={{ alignItems: "flex-start" }}>
              <span style={{ color: "var(--primary)", display: "inline-flex", marginTop: 2 }}>
                <Icon name="arrow-right" size={14} />
              </span>
              <span className="tiny muted">
                In the Accessibility list, turn on the switch for Anton-CU. If it isn&apos;t
                listed, drag Anton-CU into the list, then turn it on.
              </span>
            </div>
          </div>

          <div
            className="inline"
            style={{
              marginTop: 10,
              padding: "8px 10px",
              borderRadius: "var(--radius-sm)",
              background: "var(--fill-1)",
              alignItems: "flex-start",
            }}
          >
            <span style={{ display: "inline-flex", marginTop: 1, color: "var(--text-2)" }}>
              <Icon name="grip" size={13} />
            </span>
            <span className="tiny muted">
              Drag Anton-CU into the Accessibility list above, then turn on its switch.
            </span>
          </div>

          <div
            className="inline tiny"
            style={{
              marginTop: 10,
              color: accessibilityOn ? "var(--positive)" : "var(--warning)",
            }}
          >
            <Icon name={accessibilityOn ? "check-circle" : "clock"} size={13} />
            <span>
              {accessibilityOn
                ? "Accessibility is on."
                : "Waiting for the Accessibility switch to be turned on."}
            </span>
          </div>
        </div>
        <p className="tiny muted" style={{ textAlign: "center", margin: "10px 0 0" }}>
          Guiding — Anton-CU opens the exact System Settings pane and polls until the switch is on.
        </p>
      </div>
    </div>
  );
}
