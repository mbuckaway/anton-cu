import type { ButtonHTMLAttributes, ReactNode } from "react";
import { AntonMark } from "./AntonMark";
import { Icon, type IconName } from "./icons";

export type Tone = "neutral" | "ok" | "warn" | "danger" | "primary";

export function MenuBar({ theme }: { theme: "light" | "dark" }) {
  return (
    <div className="menubar" data-testid="menu-bar">
      <div className="menubar__left">
        <span className="menubar__brand">
          <span className="menubar__mark">
            <AntonMark height={13} monochrome />
          </span>
          Anton-CU
        </span>
        <span className="menubar__item">File</span>
        <span className="menubar__item">Edit</span>
        <span className="menubar__item">View</span>
      </div>
      <div className="menubar__right">
        <span className="menubar__local">
          <Icon name="shield-check" size={13} /> Local only
        </span>
        <span className="menubar__status-item" data-testid="menu-bar-status-item">
          <AntonMark height={12} monochrome />
        </span>
        <span className="menubar__glyphs" aria-hidden="true">
          <svg width="16" height="12" viewBox="0 0 16 12" fill="none" stroke="currentColor" strokeWidth="1.3">
            <path d="M1.5 4.2a9.5 9.5 0 0113 0M4 6.6a6 6 0 018 0M6.4 9a2.7 2.7 0 013.2 0" />
            <circle cx="8" cy="10.4" r="0.7" fill="currentColor" stroke="none" />
          </svg>
          <span className="battery" />
        </span>
        <span className="menubar__item">{theme === "dark" ? "9:41 PM" : "9:41 AM"}</span>
      </div>
    </div>
  );
}

type PanelProps = {
  title: string;
  subtitle?: string;
  logo?: ReactNode;
  back?: { label: string; href: string };
  actions?: ReactNode;
  footer?: ReactNode;
  wide?: boolean;
  center?: boolean;
  children: ReactNode;
  testId?: string;
};

export function Panel({
  title,
  subtitle,
  logo = <AntonMark height={20} />,
  back,
  actions,
  footer,
  wide,
  center,
  children,
  testId,
}: PanelProps) {
  return (
    <section
      className={["panel", wide ? "panel--wide" : "", center ? "panel--center" : ""].join(" ").trim()}
      data-testid={testId ?? "panel"}
      aria-label={title}
    >
      <header className="panel__header">
        <div className="panel__logo" aria-hidden="true">
          {logo}
        </div>
        <div className="panel__heading">
          {back ? (
            <a className="panel__back" href={back.href} data-testid="panel-back">
              <Icon name="chevron-left" size={13} />
              {back.label}
            </a>
          ) : null}
          <h1 className="panel__title">{title}</h1>
          {subtitle ? <p className="panel__subtitle">{subtitle}</p> : null}
        </div>
        {actions ? <div className="panel__actions">{actions}</div> : null}
      </header>
      <div className="panel__body">{children}</div>
      {footer ? <footer className="panel__footer">{footer}</footer> : null}
    </section>
  );
}

export function IconButton({
  icon,
  label,
  ...rest
}: ButtonHTMLAttributes<HTMLButtonElement> & { icon: IconName; label: string }) {
  return (
    <button className="icon-btn" type="button" aria-label={label} title={label} {...rest}>
      <Icon name={icon} size={17} />
    </button>
  );
}

export function Button({
  variant = "default",
  size,
  block,
  children,
  ...rest
}: ButtonHTMLAttributes<HTMLButtonElement> & {
  variant?: "default" | "primary" | "danger" | "ghost";
  size?: "sm";
  block?: boolean;
}) {
  const classes = [
    "btn",
    variant !== "default" ? `btn--${variant}` : "",
    size === "sm" ? "btn--sm" : "",
    block ? "btn--block" : "",
  ]
    .filter(Boolean)
    .join(" ");
  return (
    <button className={classes} type="button" {...rest}>
      {children}
    </button>
  );
}

export function Switch({
  checked,
  onChange,
  label,
  testId,
}: {
  checked: boolean;
  onChange: () => void;
  label: string;
  testId: string;
}) {
  return (
    <button
      className="switch"
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      data-testid={testId}
      onClick={onChange}
    />
  );
}

export function Badge({
  tone = "neutral",
  testId,
  children,
}: {
  tone?: Tone;
  testId?: string;
  children: ReactNode;
}) {
  return (
    <span className={`badge badge--${tone}`} data-testid={testId}>
      {children}
    </span>
  );
}

export function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className="section">
      <div className="section__title">{title}</div>
      {children}
    </div>
  );
}

export function Card({ children }: { children: ReactNode }) {
  return <div className="card">{children}</div>;
}

export function Row({
  icon,
  title,
  subtitle,
  trailing,
  testId,
}: {
  icon: IconName;
  title: string;
  subtitle?: string;
  trailing?: ReactNode;
  testId?: string;
}) {
  return (
    <div className="row" data-testid={testId}>
      <div className="row__icon" aria-hidden="true">
        <Icon name={icon} size={19} />
      </div>
      <div className="row__text">
        <div className="row__title">{title}</div>
        {subtitle ? <div className="row__sub">{subtitle}</div> : null}
      </div>
      {trailing ? <div className="row__trailing">{trailing}</div> : null}
    </div>
  );
}

export function StatusRow({
  icon,
  title,
  subtitle,
  status,
  action,
  testId,
}: {
  icon: IconName;
  title: string;
  subtitle?: string;
  status: ReactNode;
  action?: ReactNode;
  testId?: string;
}) {
  return (
    <div className="status-row" data-testid={testId}>
      <div className="status-row__icon" aria-hidden="true">
        <Icon name={icon} size={15} />
      </div>
      <div className="status-row__text">
        <div className="status-row__title">{title}</div>
        {subtitle ? <div className="status-row__sub">{subtitle}</div> : null}
      </div>
      {status}
      {action}
    </div>
  );
}

export function AgentRow({
  name,
  initials,
  tone,
  detail,
  connected,
  testId,
}: {
  name: string;
  initials: string;
  tone: "claude" | "codex" | "gemini" | "kimi" | "other";
  detail: string;
  connected: boolean;
  testId: string;
}) {
  return (
    <div className="row" data-testid={`agent-${testId}`}>
      <div className={`agent-logo agent-logo--${tone}`} aria-hidden="true">
        {initials}
      </div>
      <div className="row__text">
        <div className="row__title">{name}</div>
        <div className="row__sub">{detail}</div>
      </div>
      <div className="row__trailing">
        {connected ? <Badge tone="ok">Enabled</Badge> : null}
        <Button
          size="sm"
          aria-label={`Copy setup for ${name}`}
          data-testid={`toggle-agent-${testId}`}
          onClick={() => undefined}
        >
          Copy setup
        </Button>
      </div>
    </div>
  );
}

export function SecurityLine({
  children,
  neutral,
}: {
  children: ReactNode;
  neutral?: boolean;
}) {
  return (
    <div className={`security-line${neutral ? " security-line--neutral" : ""}`} data-testid="security-line">
      <Icon name={neutral ? "lock" : "shield-check"} size={13} />
      <span>{children}</span>
    </div>
  );
}

export function CodeBlock({ children }: { children: ReactNode }) {
  return <pre className="code">{children}</pre>;
}

export function Divider() {
  return <div className="divider" role="presentation" />;
}

export function Dialog({
  title,
  children,
  footer,
  onClose,
  testId,
}: {
  title: string;
  children: ReactNode;
  footer?: ReactNode;
  onClose?: () => void;
  testId: string;
}) {
  const titleId = `${testId}-title`;
  return (
    <div className="scrim" data-testid={testId}>
      <div className="dialog" role="dialog" aria-modal="true" aria-labelledby={titleId}>
        <div className="inline" style={{ alignItems: "flex-start", justifyContent: "space-between" }}>
          <h2 className="dialog__title" id={titleId}>
            {title}
          </h2>
          {onClose ? <IconButton icon="x" label="Close" onClick={onClose} /> : null}
        </div>
        <div className="dialog__body">{children}</div>
        {footer ? <div className="dialog__footer">{footer}</div> : null}
      </div>
    </div>
  );
}

