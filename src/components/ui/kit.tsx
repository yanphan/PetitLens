// Shared building blocks: buttons, badges, cards, segmented control, toggle, dialog.
import { useEffect, type ButtonHTMLAttributes, type ReactNode } from "react";
import type { Quality } from "../../services/types";
import { QUALITY_TEXT } from "../../lib/format";
import { FishPicture } from "./FishPicture";

const cx = (...c: (string | false | null | undefined)[]) => c.filter(Boolean).join(" ");
export { cx };

type Variant = "primary" | "secondary" | "danger-outline" | "danger" | "ghost";
type Size = "sm" | "md" | "lg" | "xl";

const VARIANT: Record<Variant, string> = {
  primary: "bg-brand text-on-brand hover:brightness-110 font-semibold shadow-[inset_0_-2px_0_rgba(0,0,0,.14),0_2px_6px_-2px_color-mix(in_srgb,var(--brand)_60%,transparent)] active:translate-y-px",
  secondary: "bg-surface text-ink border border-line shadow-[inset_0_-2px_0_var(--line-soft)] hover:bg-surface2 active:translate-y-px",
  "danger-outline": "bg-surface text-danger border border-danger hover:bg-danger-soft font-semibold",
  danger: "bg-danger text-white hover:brightness-110 font-semibold shadow-[inset_0_-2px_0_rgba(0,0,0,.14)] active:translate-y-px",
  ghost: "text-ink2 hover:bg-surface2 hover:text-ink",
};
const SIZE: Record<Size, string> = {
  sm: "h-[26px] px-2.5 text-[12px]",
  md: "h-[30px] px-3 text-[13px]",
  lg: "h-[34px] px-3.5 text-[14px]",
  xl: "h-[38px] px-4 text-[14px]",
};

export function Button({ variant = "secondary", size = "lg", className, ...rest }:
  ButtonHTMLAttributes<HTMLButtonElement> & { variant?: Variant; size?: Size }) {
  return (
    <button
      className={cx("inline-flex items-center justify-center gap-1.5 rounded-btn whitespace-nowrap transition",
        "disabled:opacity-45 disabled:pointer-events-none focus-visible:outline-2 focus-visible:outline-brand",
        VARIANT[variant], SIZE[size], className)}
      {...rest}
    />
  );
}

const Q_CLASS: Record<Quality, string> = {
  gold: "bg-gold-soft text-gold",
  purple: "bg-purple-soft text-purple",
  normal: "bg-normal-soft text-normal",
};

export function QualityBadge({ quality }: { quality: Quality }) {
  return (
    <span className={cx("inline-flex h-5 items-center gap-1 rounded-full px-1.5 text-[11px] font-semibold", Q_CLASS[quality])}>
      <span className="size-1.5 rounded-full bg-current" />
      {QUALITY_TEXT[quality]}
    </span>
  );
}

const Q_ICON: Record<Quality, string> = {
  gold: "bg-gold-soft text-gold",
  purple: "bg-purple-soft text-purple",
  normal: "bg-surface2 text-normal",
};
export const qualityIconClass = (q: Quality) => Q_ICON[q];

type Tone = "success" | "warning" | "danger" | "muted" | "brand";
const TONE: Record<Tone, string> = {
  success: "bg-success-soft text-success",
  warning: "bg-warning-soft text-warning",
  danger: "bg-danger-soft text-danger",
  muted: "bg-surface2 text-ink2",
  brand: "bg-brand-soft text-brand",
};

export function Pill({ tone, dot, children, className }: { tone: Tone; dot?: boolean; children: ReactNode; className?: string }) {
  return (
    <span className={cx("inline-flex items-center gap-1.5 rounded-full px-2.5 h-[26px] text-[13px] font-medium whitespace-nowrap", TONE[tone], className)}>
      {dot && <span className="size-2 rounded-full bg-current" />}
      {children}
    </span>
  );
}

export function Card({ children, className, accent }: { children: ReactNode; className?: string; accent?: boolean }) {
  return (
    <section className={cx("rounded-card bg-surface p-5 shadow-card ring-1",
      accent ? "ring-brand/60 ring-2" : "ring-line/70", className)}>
      {children}
    </section>
  );
}

export function CardTitle({ children, sub, right }: { children: ReactNode; sub?: ReactNode; right?: ReactNode }) {
  return (
    <div className="mb-4 flex items-start justify-between gap-3">
      <div className="min-w-0">
        <h2 className="text-[16px] font-bold leading-6">{children}</h2>
        {sub && <p className="text-[12px] text-muted">{sub}</p>}
      </div>
      {right && <div className="flex shrink-0 items-center gap-3 text-[12px] text-ink2">{right}</div>}
    </div>
  );
}

/** Native select with the app's look. */
export function Select({ value, onChange, children, className }:
  { value: string; onChange: (v: string) => void; children: ReactNode; className?: string }) {
  return (
    <div className={cx("relative", className)}>
      <select value={value} onChange={(e) => onChange(e.target.value)}
        className="h-[32px] w-full appearance-none rounded-btn bg-surface pl-3 pr-8 shadow-[inset_0_-2px_0_var(--line-soft)] text-[13px] text-ink ring-1 ring-line outline-none hover:ring-ink2/30 focus:ring-2 focus:ring-brand">
        {children}
      </select>
      <svg className="pointer-events-none absolute right-2.5 top-1/2 -translate-y-1/2 text-muted" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round"><path d="M6 9l6 6 6-6" /></svg>
    </div>
  );
}

export function Segmented<T extends string>({ value, options, onChange, size = "md" }:
  { value: T; options: { value: T; label: string }[]; onChange: (v: T) => void; size?: "sm" | "md" }) {
  return (
    <div className="inline-flex rounded-[12px] bg-surface2 p-[3px] ring-1 ring-line/60">
      {options.map((o) => (
        <button key={o.value} onClick={() => onChange(o.value)}
          className={cx("rounded-[9px] px-3 whitespace-nowrap transition",
            size === "sm" ? "h-[24px] text-[12px]" : "h-[26px] text-[13px]",
            o.value === value ? "bg-surface text-brand-deep font-semibold shadow-[0_1px_0_var(--border),0_2px_6px_-3px_rgba(120,88,48,.3)]" : "text-ink2 hover:text-ink")}>
          {o.label}
        </button>
      ))}
    </div>
  );
}

export function Toggle({ checked, onChange, label }: { checked: boolean; onChange: (v: boolean) => void; label?: ReactNode }) {
  return (
    <label className="inline-flex cursor-pointer items-center gap-2 text-[13px]">
      <button role="switch" aria-checked={checked} onClick={() => onChange(!checked)}
        className={cx("relative h-[20px] w-[36px] rounded-full transition", checked ? "bg-brand" : "bg-line")}>
        <span className={cx("absolute top-[2px] size-4 rounded-full bg-white shadow transition-all", checked ? "left-[18px]" : "left-[2px]")} />
      </button>
      {label}
    </label>
  );
}

export function Checkbox({ checked, onChange, label }: { checked: boolean; onChange: (v: boolean) => void; label: ReactNode }) {
  return (
    <label className="inline-flex cursor-pointer items-center gap-2 text-[13px] text-ink2">
      <input type="checkbox" checked={checked} onChange={(e) => onChange(e.target.checked)} className="size-4 accent-[var(--brand)]" />
      {label}
    </label>
  );
}

export function Dialog({ title, children, footer, onClose, width = 460 }:
  { title: string; children: ReactNode; footer: ReactNode; onClose: () => void; width?: number }) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);
  return (
    <div className="fixed inset-0 z-40 flex items-center justify-center bg-[#2a1d10]/40 backdrop-blur-[2px]" onMouseDown={onClose}>
      <div className="pop rounded-card bg-surface ring-1 ring-line shadow-2xl" style={{ width }}
        onMouseDown={(e) => e.stopPropagation()} role="dialog" aria-label={title}>
        <h2 className="px-6 pt-5 text-[18px] font-semibold">{title}</h2>
        <div className="px-6 py-4">{children}</div>
        <div className="flex justify-end gap-2 border-t border-line px-6 py-3">{footer}</div>
      </div>
    </div>
  );
}

export function Empty({ title, children }: { title: string; children?: ReactNode }) {
  return (
    <div className="flex flex-col items-center justify-center gap-1 py-12 text-center">
      <span className="bob mb-2 flex h-12 items-center"><FishPicture itemId={41006} fallbackSize={34} className="h-12 opacity-50 grayscale-[.6]" /></span>
      <p className="text-[14px] font-semibold">{title}</p>
      {children && <div className="max-w-[420px] text-[13px] text-ink2">{children}</div>}
    </div>
  );
}

/** Up/down change line: "▲ 18% so với 7 ngày trước". */
export function Delta({ pct, suffix }: { pct: number | null; suffix?: string }) {
  if (pct == null) return null;
  const up = pct >= 0;
  return (
    <span className="text-[12px] text-ink2">
      <span className={cx("font-semibold", up ? "text-success" : "text-danger")}>{up ? "▲" : "▼"} {Math.abs(pct)}%</span>
      {suffix && <> {suffix}</>}
    </span>
  );
}

/** Stacked gold / purple / normal bar. */
export function QualityBar({ gold, purple, normal, className }: { gold: number; purple: number; normal: number; className?: string }) {
  const total = gold + purple + normal;
  if (!total) return <div className={cx("h-2 rounded-full bg-surface2", className)} />;
  return (
    <div className={cx("flex h-2 gap-[2px] overflow-hidden rounded-full", className)}>
      {gold > 0 && <div className="bg-gold" style={{ flex: gold }} />}
      {purple > 0 && <div className="bg-purple" style={{ flex: purple }} />}
      {normal > 0 && <div className="bg-normal" style={{ flex: normal }} />}
    </div>
  );
}
