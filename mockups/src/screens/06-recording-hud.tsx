import { useState } from "react";
import { Icon } from "../components/icons";
import { Button, Card } from "../components/ui";

export default function RecordingHud() {
  const [confirmDiscard, setConfirmDiscard] = useState(true);

  return (
    <>
      <div style={{ position: "absolute", top: 56, left: 32, width: 320 }}>
        <Card>
          <div className="card__body stack">
            <div className="inline">
              <div
                className="row__icon"
                style={{ width: 30, height: 30, background: "var(--danger-soft)", color: "var(--danger)" }}
                aria-hidden="true"
              >
                <Icon name="record" size={14} />
              </div>
              <div className="row__title">Consent</div>
            </div>
            <p className="tiny muted" style={{ margin: 0 }}>
              Recording is opt-in. Keystrokes, clicks, window content, and supported page content
              stay on this Mac.
            </p>
            <div className="inline tiny muted">
              <Icon name="clock" size={12} />
              <span>30-minute limit</span>
            </div>
            <div className="inline tiny muted" style={{ alignItems: "flex-start" }}>
              <Icon name="lock" size={12} style={{ flex: "none", marginTop: 1 }} />
              <span>Filters: excluded apps, blocked sites, private windows</span>
            </div>
          </div>
        </Card>
      </div>

      <div className="hud" role="group" aria-label="Recording controls" data-testid="recording-hud">
        <button
          className="hud__grip"
          type="button"
          aria-label="Move recording controls"
          data-testid="hud-grip"
        >
          <Icon name="grip" size={16} />
        </button>
        <span className="hud__dot" aria-hidden="true" />
        <span className="hud__time" data-testid="recording-timer">
          04:12
        </span>
        <span className="hud__label">Recording · local only</span>
        <button
          className="hud__btn hud__btn--stop"
          type="button"
          aria-label="Stop recording"
          data-testid="stop-recording"
        >
          <Icon name="stop" size={14} />
        </button>
        <button
          className="hud__btn"
          type="button"
          aria-label="Discard recording"
          data-testid="discard-recording"
          onClick={() => setConfirmDiscard((open) => !open)}
        >
          <Icon name="trash" size={14} />
        </button>
      </div>

      {confirmDiscard ? (
        <div
          style={{
            position: "absolute",
            left: "50%",
            bottom: 120,
            translate: "-50% 0",
            width: 360,
            zIndex: 30,
          }}
        >
          <Card>
            <div className="card__body stack">
              <div className="row__title">Discard this recording?</div>
              <p className="tiny muted" style={{ margin: 0 }}>
                You can&apos;t recover this recording after discarding it.
              </p>
              <div className="inline" style={{ justifyContent: "flex-end", marginTop: 4 }}>
                <Button size="sm" data-testid="cancel-discard" onClick={() => setConfirmDiscard(false)}>
                  Keep recording
                </Button>
                <Button
                  size="sm"
                  variant="danger"
                  data-testid="confirm-discard"
                  onClick={() => setConfirmDiscard(false)}
                >
                  Discard recording
                </Button>
              </div>
            </div>
          </Card>
        </div>
      ) : null}
    </>
  );
}
