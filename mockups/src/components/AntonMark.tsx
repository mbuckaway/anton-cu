// The Anton mark: an ant head/thorax/abdomen fused with circuit traces and a
// server-rack abdomen. Source artwork: anton-ui packaging/branding/svg/icon.svg.
type AntonMarkProps = {
  height?: number;
  monochrome?: boolean;
  className?: string;
};

export function AntonMark({ height = 16, monochrome = false, className }: AntonMarkProps) {
  const width = Math.round(((height * 40) / 26) * 100) / 100;
  const toneClass = monochrome ? "anton-mark__mono" : undefined;
  const classes = ["anton-mark", className].filter(Boolean).join(" ");
  return (
    <svg
      className={classes}
      width={width}
      height={height}
      viewBox="0 0 40 26"
      aria-hidden="true"
      focusable="false"
    >
      <g className={toneClass ?? "anton-mark__accent"}>
        <circle cx="7" cy="5" r="1.3" />
        <circle cx="13" cy="4.5" r="1.3" />
        <path d="M10 10L7 5M10 10l3-5.5" fill="none" strokeWidth="1.4" strokeLinecap="round" />
        <path d="M14.2 14H17.4M22.7 14H25" fill="none" strokeWidth="1.4" strokeLinecap="round" />
        <path d="M28 12.2h6.5M28 16.4h6.5" fill="none" strokeWidth="1.2" strokeLinecap="round" />
      </g>
      <g className={toneClass ?? "anton-mark__ink"}>
        <circle cx="10" cy="14" r="4.2" />
        <circle cx="19.5" cy="14" r="3.2" />
        <rect x="25" y="8" width="12.5" height="12" rx="3.2" />
        <path
          d="M17 16.8l-2.5 4.7M19.5 17.4V23M22 16.8l2.5 4.7"
          fill="none"
          strokeWidth="1.2"
          strokeLinecap="round"
        />
      </g>
    </svg>
  );
}
