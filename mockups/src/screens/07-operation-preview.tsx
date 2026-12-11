import { useState } from "react";
import { Icon } from "../components/icons";
import { Button, Card, IconButton } from "../components/ui";

type PreviewState = "waiting" | "live" | "unavailable";

const appSquare = {
  width: 18,
  height: 18,
  flex: "none",
  display: "grid",
  placeItems: "center",
  borderRadius: 4,
  background: "#2f7fd6",
  color: "#fff",
  fontSize: 10,
  fontWeight: 800,
} as const;

function LiveSkeleton() {
  return (
    <div
      style={{
        position: "relative",
        width: "100%",
        height: "100%",
        display: "flex",
        flexDirection: "column",
        background: "#f4f5f7",
      }}
    >
      <div
        style={{
          display: "flex",
          alignItems: "center",
          gap: 6,
          padding: "6px 8px",
          background: "#e3e6ea",
          borderBottom: "1px solid #d3d7dc",
        }}
      >
        <span style={{ width: 6, height: 6, borderRadius: "50%", background: "#c25b4a" }} />
        <span style={{ width: 6, height: 6, borderRadius: "50%", background: "#c99a45" }} />
        <span style={{ width: 6, height: 6, borderRadius: "50%", background: "#5b9a68" }} />
        <span
          style={{
            flex: 1,
            height: 12,
            marginLeft: 2,
            borderRadius: 6,
            background: "#f7f8f9",
            border: "1px solid #d3d7dc",
          }}
        />
      </div>
      <div style={{ flex: 1, display: "grid", gridTemplateColumns: "58px 1fr", gap: 10, padding: 10 }}>
        <div className="stack" style={{ gap: 6 }}>
          <span style={{ height: 8, borderRadius: 4, background: "#c9ced5" }} />
          <span style={{ height: 8, borderRadius: 4, background: "#d8dce1" }} />
          <span style={{ height: 8, width: "78%", borderRadius: 4, background: "#d8dce1" }} />
          <span style={{ height: 8, borderRadius: 4, background: "#d8dce1" }} />
        </div>
        <div className="stack" style={{ gap: 6 }}>
          <span style={{ height: 12, width: "68%", borderRadius: 4, background: "#c2c8d0" }} />
          <span style={{ height: 7, width: "92%", borderRadius: 4, background: "#d8dce1" }} />
          <span style={{ height: 7, width: "86%", borderRadius: 4, background: "#d8dce1" }} />
          <span style={{ height: 7, width: "90%", borderRadius: 4, background: "#d8dce1" }} />
          <span style={{ height: 7, width: "64%", borderRadius: 4, background: "#d8dce1" }} />
        </div>
      </div>
      <span
        aria-hidden="true"
        style={{
          position: "absolute",
          left: "62%",
          top: "58%",
          width: 11,
          height: 11,
          borderRadius: "50%",
          background: "#1b1f24",
          border: "2px solid #fff",
          boxShadow: "0 1px 3px rgba(0, 0, 0, 0.35)",
        }}
      />
    </div>
  );
}

export default function OperationPreview() {
  const [state, setState] = useState<PreviewState>("live");

  return (
    <>
      <div className="preview" data-testid="preview-window">
        <div className="preview__toolbar">
          <span style={appSquare} aria-hidden="true">
            S
          </span>
          <span
            style={{
              flex: 1,
              minWidth: 0,
              overflow: "hidden",
              whiteSpace: "nowrap",
              textOverflow: "ellipsis",
            }}
          >
            Safari — Example
          </span>
          <IconButton
            icon="x"
            label="Close preview"
            data-testid="preview-close"
            style={{ color: "#e9ebee", width: 24, height: 24 }}
          />
        </div>

        <div
          className="inline"
          style={{ padding: "7px 10px", borderBottom: "1px solid var(--separator)" }}
        >
          <div className="segmented" role="group" aria-label="Preview state">
            <button
              type="button"
              aria-pressed={state === "waiting"}
              data-testid="preview-state-waiting"
              onClick={() => setState("waiting")}
            >
              Waiting
            </button>
            <button
              type="button"
              aria-pressed={state === "live"}
              data-testid="preview-state-live"
              onClick={() => setState("live")}
            >
              Live
            </button>
            <button
              type="button"
              aria-pressed={state === "unavailable"}
              data-testid="preview-state-unavailable"
              onClick={() => setState("unavailable")}
            >
              Unavailable
            </button>
          </div>
        </div>

        <div
          className="preview__canvas"
          aria-live="polite"
          style={
            state === "live"
              ? { padding: 0, placeItems: "stretch", position: "relative" }
              : { position: "relative" }
          }
        >
          {state === "waiting" ? <span>Waiting for live frames…</span> : null}
          {state === "live" ? <LiveSkeleton /> : null}
          {state === "unavailable" ? (
            <div className="stack" style={{ alignItems: "center", gap: 8 }}>
              <span>Preview unavailable. Retry.</span>
              <Button size="sm" data-testid="preview-retry">
                <Icon name="refresh" size={12} />
                Retry
              </Button>
            </div>
          ) : null}
        </div>
      </div>

      <div className="preview" data-testid="preview-paused" style={{ top: 344, right: 30, width: 280 }}>
        <div className="preview__toolbar">
          <span style={appSquare} aria-hidden="true">
            S
          </span>
          <span
            style={{
              flex: 1,
              minWidth: 0,
              overflow: "hidden",
              whiteSpace: "nowrap",
              textOverflow: "ellipsis",
            }}
          >
            Safari — Paused
          </span>
          <span style={{ fontSize: 10, opacity: 0.65 }}>Paused</span>
        </div>
        <div className="preview__canvas" style={{ padding: 16 }}>
          <div className="stack" style={{ alignItems: "center", gap: 8 }}>
            <span>Preview paused. Retry.</span>
            <Button size="sm" data-testid="preview-retry-paused">
              <Icon name="refresh" size={12} />
              Retry
            </Button>
          </div>
        </div>
      </div>

      <div style={{ position: "absolute", left: 32, bottom: 64, width: 340 }}>
        <Card>
          <div className="card__body stack">
            <div className="inline">
              <div
                className="row__icon"
                style={{ width: 30, height: 30 }}
                aria-hidden="true"
              >
                <Icon name="shield-check" size={15} />
              </div>
              <div className="row__title">Local preview</div>
            </div>
            <p className="tiny muted" style={{ margin: 0 }}>
              The preview is local. Frames never leave this Mac.
            </p>
            <div className="tiny muted">Preview stack: top-right, capped, draggable.</div>
          </div>
        </Card>
      </div>
    </>
  );
}
