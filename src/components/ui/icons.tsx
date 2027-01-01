// Small stroke icons drawn for this app (24×24 grid).
import type { SVGProps } from "react";

type P = SVGProps<SVGSVGElement> & { size?: number };

function Svg({ size = 18, children, ...rest }: P) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor"
      strokeWidth={1.8} strokeLinecap="round" strokeLinejoin="round" aria-hidden {...rest}>
      {children}
    </svg>
  );
}

export const IconSun = (p: P) => (
  <Svg {...p}><circle cx="12" cy="12" r="4" /><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" /></Svg>
);
export const IconChart = (p: P) => (
  <Svg {...p}><path d="M3 21h18M6 17V11M11 17V6M16 17v-4M20 17V9" /></Svg>
);
export const IconFlag = (p: P) => (
  <Svg {...p}><path d="M5 21V4M5 4h11l-2 4 2 4H5" /></Svg>
);
export const IconGear = (p: P) => (
  <Svg {...p}><circle cx="12" cy="12" r="3" /><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z" /></Svg>
);
export const IconFish = (p: P) => (
  <Svg {...p}><path d="M3 7c1.5 1.6 2 3.2 2 5s-.5 3.4-2 5c2.5-.2 4-1.2 5-2.4C9.8 17 12.3 18 15 18c3.5 0 6-2.7 6-6s-2.5-6-6-6c-2.7 0-5.2 1-7 3.4C7 8.2 5.5 7.2 3 7z" /><circle cx="16.5" cy="11" r=".6" fill="currentColor" /></Svg>
);
export const IconClock = (p: P) => (
  <Svg {...p}><circle cx="12" cy="12" r="9" /><path d="M12 7v5l3 2" /></Svg>
);
export const IconTrend = (p: P) => (
  <Svg {...p}><path d="M3 17l6-6 4 4 7-7M15 8h5v5" /></Svg>
);
export const IconTrash = (p: P) => (
  <Svg {...p}><path d="M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3" /></Svg>
);
export const IconCopy = (p: P) => (
  <Svg {...p}><rect x="9" y="9" width="11" height="11" rx="2" /><path d="M5 15V5a2 2 0 0 1 2-2h8" /></Svg>
);
export const IconInfo = (p: P) => (
  <Svg {...p}><circle cx="12" cy="12" r="9" /><path d="M12 11v5M12 8h.01" /></Svg>
);
export const IconSearch = (p: P) => (
  <Svg {...p}><circle cx="11" cy="11" r="7" /><path d="M20 20l-3.5-3.5" /></Svg>
);
export const IconStop = (p: P) => (
  <Svg {...p}><rect x="6" y="6" width="12" height="12" rx="1.5" fill="currentColor" stroke="none" /></Svg>
);
export const IconMin = (p: P) => <Svg {...p}><path d="M5 12h14" /></Svg>;
export const IconMax = (p: P) => <Svg {...p}><rect x="5" y="5" width="14" height="14" rx="1.5" /></Svg>;
export const IconClose = (p: P) => <Svg {...p}><path d="M6 6l12 12M18 6L6 18" /></Svg>;
export const IconChevronsLeft = (p: P) => <Svg {...p}><path d="M11 17l-5-5 5-5M18 17l-5-5 5-5" /></Svg>;
export const IconChevronsRight = (p: P) => <Svg {...p}><path d="M13 17l5-5-5-5M6 17l5-5-5-5" /></Svg>;

/** App mark: a fish in a rounded brand square. */
export function Logo({ size = 22 }: { size?: number }) {
  return (
    <span className="sea inline-flex items-center justify-center rounded-[7px] text-white shadow-[inset_0_-2px_0_rgba(0,0,0,.18)]"
      style={{ width: size, height: size }}>
      <IconFish size={size * 0.72} strokeWidth={2.2} />
    </span>
  );
}
