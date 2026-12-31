import { useState } from "react";
import { Icon } from "../components/icons";
import {
  Badge,
  Button,
  Card,
  IconButton,
  StatusRow,
} from "../components/ui";

type Step = "idle" | "checked" | "applied";
type GuidePhase = "accessibility" | "screen-recording" | "screen-recording-on" | "done";
type GuideVariant = "legacy" | "modern";

function readHashQuery(): URLSearchParams {
  const raw = window.location.hash.replace(/^#\/?/, "");
  const [, query] = raw.split("?");
  return new URLSearchParams(query ?? "");
}

function readGuidePhase(): GuidePhase {
  const phase = readHashQuery().get("phase");
  if (
    phase === "accessibility" ||
    phase === "screen-recording" ||
    phase === "screen-recording-on" ||
    phase === "done"
  ) {
    return phase;
  }
  return "screen-recording";
}

function readGuideVariant(): GuideVariant {
  return readHashQuery().get("variant") === "modern" ? "modern" : "legacy";
}

const noteCopy = [
  "Turning on Screen Recording may require relaunching Anton-CU. Full Disk Access cannot be prompted: add Anton-CU in System Settings ▸ Privacy & Security ▸ Full Disk Access, and it is only needed for Safari automation.",
  "Turning on Screen Recording may require relaunching Anton-CU. To allow app control, use System Settings ▸ Privacy & Security ▸ System & App Protection Override: choose +, then Choose App, select Anton-CU, and enable it. Full Disk Access cannot be prompted: add Anton-CU in System Settings ▸ Privacy & Security ▸ Full Disk Access, and it is only needed for Safari automation.",
];

const guideTitleCopy = [
  "System Settings · Privacy & Security · Accessibility",
  "System Settings · Privacy & Security · System & App Protection Override",
];

const settingsToggleCopy = [
  "Allow Anton-CU in Accessibility",
  "Add Anton-CU in System & App Protection Override",
];

const accessibilityHintCopy = [
  "In the Accessibility list, turn on the switch for Anton-CU. If it isn't listed, drag Anton-CU into the list, then turn it on.",
  "In System Settings ▸ Privacy & Security ▸ System & App Protection Override, choose + and Choose App, select Anton-CU, and enable it.",
];

const screenRecordingHintCopy = [
  "In the Screen Recording list, turn on the switch for Anton-CU. If it isn't listed, drag Anton-CU into the list, then turn it on. Then choose Finish & apply to relaunch Anton-CU.",
  "In Settings ▸ Privacy & Security ▸ Screen Recording, choose + and Choose App, select Anton-CU, and turn it on. Then choose Finish & apply to relaunch Anton-CU.",
];

const dragHintCopy = [
  "Drag Anton-CU into the Accessibility list above, then turn on its switch.",
  "Use + and Choose App in System & App Protection Override to select Anton-CU, then enable it.",
];

const accessibilityStatusWaitingCopy = [
  "Waiting for the Accessibility switch to be turned on.",
  "Waiting for Anton-CU to be enabled in System & App Protection Override.",
];

const screenRecordingStatusWaitingCopy = [
  "Waiting for the Screen Recording switch to be turned on.",
  "Waiting for Anton-CU to be enabled in Screen Recording.",
];

const screenRecordingStatusOnCopy =
  "Screen Recording is on. Choose Finish & apply to relaunch Anton-CU.";
const appliedCopy = "Permissions applied. Anton-CU can now operate apps on this Mac.";

const phaseOrder: Record<GuidePhase, number> = {
  accessibility: 0,
  "screen-recording": 1,
  "screen-recording-on": 1,
  done: 2,
};

const guideSteps = [
  { order: 0, testId: "guide-step-accessibility", label: "Accessibility" },
  { order: 1, testId: "guide-step-screen-recording", label: "Screen Recording" },
  { order: 2, testId: "guide-step-done", label: "Done" },
];

function AppMark({ size }: { size: number }) {
  return (
    <span
      aria-hidden="true"
      className="guide-app-mark"
      style={{
        width: size,
        height: size,
        borderRadius: size >= 40 ? 12 : 7,
        fontSize: size >= 40 ? 20 : 12,
      }}
    >
      A
    </span>
  );
}

export default function PermissionsOnboarding() {
  const [cardOpen, setCardOpen] = useState(true);
  const [guideOpen, setGuideOpen] = useState(true);
  const [step, setStep] = useState<Step>("idle");
  const [guidePhase, setGuidePhase] = useState<GuidePhase>(() => readGuidePhase());
  const guideVariant = readGuideVariant();
  const variant = guideVariant === "modern" ? 1 : 0;

  const accessibilityGranted = guidePhase !== "accessibility";
  const screenRecordingGranted =
    guidePhase === "screen-recording-on" || guidePhase === "done";

  const currentStepOrder = phaseOrder[guidePhase];
  const showsAppAffordance = guidePhase !== "done";
  const showsApply =
    guidePhase === "screen-recording" || guidePhase === "screen-recording-on";
  const statusPositive =
    guidePhase === "done" || guidePhase === "screen-recording-on";

  let hintCopy = screenRecordingHintCopy[variant];
  if (guidePhase === "accessibility") {
    hintCopy = accessibilityHintCopy[variant];
  } else if (guidePhase === "done") {
    hintCopy = appliedCopy;
  }

  let statusCopy = screenRecordingStatusWaitingCopy[variant];
  if (guidePhase === "accessibility") {
    statusCopy = accessibilityStatusWaitingCopy[variant];
  } else if (guidePhase === "screen-recording-on") {
    statusCopy = screenRecordingStatusOnCopy;
  } else if (guidePhase === "done") {
    statusCopy = appliedCopy;
  }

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
                status={
                  accessibilityGranted ? (
                    <Badge tone="ok">Granted</Badge>
                  ) : (
                    <Badge tone="warn">Needs action</Badge>
                  )
                }
                testId="onboarding-permission-accessibility"
              />
              <StatusRow
                icon="eye"
                title="Screen Recording"
                subtitle="Read the screen to identify where to act"
                status={
                  screenRecordingGranted ? (
                    <Badge tone="ok">Granted</Badge>
                  ) : (
                    <Badge tone="warn">Needs action</Badge>
                  )
                }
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
              {noteCopy[variant]}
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

      {guideOpen ? (
        <div style={{ width: 430 }}>
          <div
            className="onboarding-card guide-panel"
            data-testid="onboarding-guide"
            style={{ position: "relative", top: 0, left: 0, translate: "none" }}
          >
            <div className="settings-pane">
              <div className="settings-pane__titlebar">
                <Icon name="gear" size={13} />
                <span style={{ flex: 1, lineHeight: 1.3 }}>{guideTitleCopy[variant]}</span>
                <IconButton
                  icon="x"
                  label="Close"
                  data-testid="guide-close"
                  onClick={() => setGuideOpen(false)}
                />
              </div>
              <div className="settings-pane__row">
                <AppMark size={26} />
                <div className="row__text">
                  <div className="row__title">Anton-CU</div>
                </div>
                <Button size="sm" data-testid="settings-accessibility-toggle">
                  {settingsToggleCopy[variant]}
                </Button>
              </div>
            </div>

            <div className="guide-panel__steps" aria-label="Permission guide steps">
              {guideSteps.map((item) => {
                const isCurrent = item.order === currentStepOrder;
                const isComplete = item.order < currentStepOrder;
                const className = [
                  "guide-step",
                  isCurrent ? "guide-step--current" : "",
                  isComplete ? "guide-step--complete" : "",
                ]
                  .filter(Boolean)
                  .join(" ");
                return (
                  <span key={item.testId} className={className} data-testid={item.testId}>
                    {isComplete ? <Icon name="check" size={11} /> : null}
                    {item.label}
                  </span>
                );
              })}
            </div>

            <p className="guide-panel__hint" data-testid="guide-hint">
              {hintCopy}
            </p>

            {showsAppAffordance && variant === 0 ? (
              <>
                <div
                  className="guide-panel__app guide-panel__app--drag"
                  role="button"
                  tabIndex={0}
                  aria-label={dragHintCopy[variant]}
                  data-testid="guide-app-drag"
                >
                  <AppMark size={48} />
                  <span className="row__title">Anton-CU</span>
                </div>
                <p className="guide-panel__app-hint">{dragHintCopy[variant]}</p>
              </>
            ) : null}

            {showsAppAffordance && variant === 1 ? (
              <div className="guide-panel__app" data-testid="guide-app-choose">
                <AppMark size={48} />
                <div className="row__text">
                  <div className="inline" style={{ gap: 8 }}>
                    <span className="row__title">Anton-CU</span>
                    <Badge tone="primary">+ → Choose App</Badge>
                  </div>
                  <p className="guide-panel__app-hint">{dragHintCopy[variant]}</p>
                </div>
              </div>
            ) : null}

            <div
              className={`guide-panel__status${statusPositive ? " guide-panel__status--ok" : ""}`}
              data-testid="guide-status"
            >
              <Icon name="check-circle" size={13} />
              <span>{statusCopy}</span>
            </div>

            {showsApply ? (
              <div className="guide-panel__apply">
                <Button
                  block
                  variant="primary"
                  data-testid="permissions-apply"
                  onClick={() => {
                    setStep("applied");
                    setGuidePhase("done");
                  }}
                >
                  Finish &amp; apply
                </Button>
              </div>
            ) : null}
          </div>
          <p className="tiny muted" style={{ textAlign: "center", margin: "10px 0 0" }}>
            Guiding — Anton-CU docks the guide below System Settings and polls until the switch is
            on. Preview variants with <code>?variant=modern</code> and{" "}
            <code>?phase=accessibility|screen-recording-on|done</code>.
          </p>
        </div>
      ) : null}
    </div>
  );
}
