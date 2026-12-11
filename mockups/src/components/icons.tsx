import type { ReactNode, SVGProps } from "react";

export type IconName =
  | "computer"
  | "browser"
  | "shield"
  | "shield-check"
  | "gear"
  | "chevron-left"
  | "chevron-right"
  | "check"
  | "check-circle"
  | "alert"
  | "key"
  | "eye"
  | "record"
  | "stop"
  | "trash"
  | "grip"
  | "download"
  | "package"
  | "lock"
  | "globe"
  | "refresh"
  | "copy"
  | "pin"
  | "x"
  | "sun"
  | "moon"
  | "grid"
  | "arrow-right"
  | "sparkle"
  | "plug"
  | "clock"
  | "external"
  | "user"
  | "list";

const paths: Record<IconName, ReactNode> = {
  computer: (
    <>
      <rect x="2.5" y="3.5" width="15" height="10.5" rx="2" />
      <path d="M7 17.5h6M10 14v3.5" />
      <path d="M13.5 8.5v3.5l1.6-1.2 1.4 1.2V8.5z" />
    </>
  ),
  browser: (
    <>
      <circle cx="10" cy="10" r="7" />
      <path d="M10 3c2.4 2.1 3.6 4.5 3.6 7s-1.2 4.9-3.6 7c-2.4-2.1-3.6-4.5-3.6-7S7.6 5.1 10 3z" />
      <path d="M3.4 7.6c4.2 1.2 8.9 1.2 13.2 0M3.4 12.4c4.2-1.2 8.9-1.2 13.2 0" />
    </>
  ),
  shield: (
    <>
      <path d="M10 2.8l6 2.1v4.9c0 3.9-2.7 6.3-6 7.4-3.3-1.1-6-3.5-6-7.4V4.9l6-2.1z" />
      <path d="M7.4 10.1l1.8 1.8 3.5-3.6" />
    </>
  ),
  "shield-check": (
    <>
      <path d="M10 2.8l6 2.1v4.9c0 3.9-2.7 6.3-6 7.4-3.3-1.1-6-3.5-6-7.4V4.9l6-2.1z" />
      <path d="M7.2 10l2 2 3.8-4" />
    </>
  ),
  gear: (
    <>
      <path d="M8.6 2.8h2.8l.4 2 1.5.9 2-.6 1.4 2.4-1.5 1.5v1.8l1.5 1.5-1.4 2.4-2-.6-1.5.9-.4 2H8.6l-.4-2-1.5-.9-2 .6-1.4-2.4L4.8 11V9.2L3.3 7.7l1.4-2.4 2 .6 1.5-.9z" />
      <circle cx="10" cy="10" r="2.3" />
    </>
  ),
  "chevron-left": <path d="M12.5 4.5L7 10l5.5 5.5" />,
  "chevron-right": <path d="M7.5 4.5L13 10l-5.5 5.5" />,
  check: <path d="M4 10.5l4 4 8-9" />,
  "check-circle": (
    <>
      <circle cx="10" cy="10" r="7.2" />
      <path d="M6.8 10.2l2.2 2.2 4.3-4.5" />
    </>
  ),
  alert: (
    <>
      <path d="M10 3.2l7 12.2H3z" />
      <path d="M10 8v3.2M10 13.6v.1" />
    </>
  ),
  key: (
    <>
      <circle cx="7" cy="10" r="3.2" />
      <path d="M10.2 10H17M14.4 10v2.4M16.2 10v1.8" />
    </>
  ),
  eye: (
    <>
      <path d="M2.5 10S5.2 5.5 10 5.5 17.5 10 17.5 10 14.8 14.5 10 14.5 2.5 10 2.5 10z" />
      <circle cx="10" cy="10" r="2.2" />
    </>
  ),
  record: <circle cx="10" cy="10" r="5.5" />,
  stop: <rect x="5.5" y="5.5" width="9" height="9" rx="1.6" />,
  trash: (
    <>
      <path d="M4 6h12M8 6V4.5h4V6M6 6l.7 10.5h6.6L14 6" />
      <path d="M8.5 9v4.5M11.5 9v4.5" />
    </>
  ),
  grip: (
    <>
      <circle cx="7" cy="7" r="0.9" />
      <circle cx="13" cy="7" r="0.9" />
      <circle cx="7" cy="10" r="0.9" />
      <circle cx="13" cy="10" r="0.9" />
      <circle cx="7" cy="13" r="0.9" />
      <circle cx="13" cy="13" r="0.9" />
    </>
  ),
  download: (
    <>
      <path d="M10 3.5v8M6.5 8.5l3.5 3.5 3.5-3.5" />
      <path d="M4 14v2.5h12V14" />
    </>
  ),
  package: (
    <>
      <path d="M10 2.8l6.5 3.6v7.2L10 17.2l-6.5-3.6V6.4z" />
      <path d="M3.8 6.6L10 10l6.2-3.4M10 10v7" />
    </>
  ),
  lock: (
    <>
      <rect x="4.2" y="9" width="11.6" height="7.6" rx="1.8" />
      <path d="M6.6 9V6.8a3.4 3.4 0 016.8 0V9" />
    </>
  ),
  globe: (
    <>
      <circle cx="10" cy="10" r="7" />
      <path d="M3.2 7.8h13.6M3.2 12.2h13.6M10 3c2.2 2 3.3 4.4 3.3 7s-1.1 5-3.3 7c-2.2-2-3.3-4.4-3.3-7S7.8 5 10 3z" />
    </>
  ),
  refresh: (
    <>
      <path d="M16 8.5A6.2 6.2 0 105 6" />
      <path d="M4.2 3.5V7h3.5" />
    </>
  ),
  copy: (
    <>
      <rect x="7" y="7" width="9" height="9" rx="1.6" />
      <path d="M13 7V5.2A1.2 1.2 0 0011.8 4H5.2A1.2 1.2 0 004 5.2v6.6A1.2 1.2 0 005.2 13H7" />
    </>
  ),
  pin: (
    <>
      <path d="M7 3.5h6l-1 4.2 2.5 2.3H5.5L8 7.7z" />
      <path d="M10 10v6.5" />
    </>
  ),
  x: <path d="M5 5l10 10M15 5L5 15" />,
  sun: (
    <>
      <circle cx="10" cy="10" r="3.4" />
      <path d="M10 2.4v1.8M10 15.8v1.8M2.4 10h1.8M15.8 10h1.8M4.6 4.6l1.3 1.3M14.1 14.1l1.3 1.3M15.4 4.6l-1.3 1.3M5.9 14.1l-1.3 1.3" />
    </>
  ),
  moon: <path d="M15.5 12.2A6 6 0 017.8 4.5a6.2 6.2 0 107.7 7.7z" />,
  grid: (
    <>
      <rect x="3.5" y="3.5" width="5.2" height="5.2" rx="1" />
      <rect x="11.3" y="3.5" width="5.2" height="5.2" rx="1" />
      <rect x="3.5" y="11.3" width="5.2" height="5.2" rx="1" />
      <rect x="11.3" y="11.3" width="5.2" height="5.2" rx="1" />
    </>
  ),
  "arrow-right": <path d="M4 10h11M11 6l4 4-4 4" />,
  sparkle: (
    <>
      <path d="M10 2.8l1.5 4.1 4.1 1.5-4.1 1.5L10 14l-1.5-4.1L4.4 8.4l4.1-1.5z" />
      <path d="M15.2 13.2l.7 1.8 1.8.7-1.8.7-.7 1.8-.7-1.8-1.8-.7 1.8-.7z" />
    </>
  ),
  plug: (
    <>
      <path d="M7 3v4M13 3v4" />
      <path d="M5.5 7h9v2.8a4.5 4.5 0 01-9 0z" />
      <path d="M10 14.3V17" />
    </>
  ),
  clock: (
    <>
      <circle cx="10" cy="10" r="7" />
      <path d="M10 5.8V10l3 1.8" />
    </>
  ),
  external: (
    <>
      <path d="M11 4h5v5" />
      <path d="M16 4l-6.5 6.5" />
      <path d="M14 11.5V15a1.5 1.5 0 01-1.5 1.5H5.5A1.5 1.5 0 014 15V7.5A1.5 1.5 0 015.5 6H9" />
    </>
  ),
  user: (
    <>
      <circle cx="10" cy="7" r="3.2" />
      <path d="M4.5 16.5c.6-3 2.8-4.6 5.5-4.6s4.9 1.6 5.5 4.6" />
    </>
  ),
  list: (
    <>
      <path d="M7 5.5h9M7 10h9M7 14.5h9" />
      <circle cx="4" cy="5.5" r="0.9" />
      <circle cx="4" cy="10" r="0.9" />
      <circle cx="4" cy="14.5" r="0.9" />
    </>
  ),
};

type Props = SVGProps<SVGSVGElement> & {
  name: IconName;
  size?: number;
};

export function Icon({ name, size = 18, strokeWidth = 1.6, ...rest }: Props) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 20 20"
      fill="none"
      stroke="currentColor"
      strokeWidth={strokeWidth}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
      {...rest}
    >
      {paths[name]}
    </svg>
  );
}
