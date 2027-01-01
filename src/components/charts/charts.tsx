// Hand-written SVG charts: hour bars, daily stacked bars, quality donut.
import { useState } from "react";
import type { Day } from "../../services/types";
import { num, shortDay, xu } from "../../lib/format";

/** Hour of the play day (0 = 06:00) for a local hour. */
export const cycleIndex = (hour: number) => (hour - 6 + 24) % 24;
export const cycleLabel = (i: number) => String((i + 6) % 24).padStart(2, "0");

function Tooltip({ x, text }: { x: number; text: string }) {
  return (
    <div className="pointer-events-none absolute -top-2 z-10 -translate-x-1/2 -translate-y-full whitespace-nowrap rounded-[6px] bg-tooltip px-2 py-1 text-[12px] text-white shadow"
      style={{ left: `${x}%` }}>
      {text}
    </div>
  );
}

/** 24 bars from 06:00 to 05:00. `now` outlines the current hour; peak hours get the full brand color. */
export function HourBars({ data, now, height = 170, soft = false }: { data: number[]; now?: number; height?: number; soft?: boolean }) {
  const [hover, setHover] = useState<number | null>(null);
  const max = Math.max(1, ...data);
  const peak = Math.max(...data);
  const W = 24 * 10;
  return (
    <div className="relative">
      {hover != null && (
        <Tooltip x={((hover + 0.5) / 24) * 100}
          text={`${cycleLabel(hover)}:00 – ${cycleLabel(hover)}:59 · ${data[hover]} con`} />
      )}
      <svg viewBox={`0 0 ${W} 100`} preserveAspectRatio="none" className="block w-full" style={{ height }}
        onMouseLeave={() => setHover(null)}>
        <defs>
          <linearGradient id="hourbar" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stopColor="var(--sea-1)" /><stop offset="1" stopColor="var(--brand)" />
          </linearGradient>
        </defs>
        {data.map((v, i) => {
          const h = v ? Math.max(3, (v / max) * 96) : 1.2;
          const isPeak = soft && v > 0 && v >= peak * 0.75;
          const fill = !v ? "var(--border)" : soft && !isPeak ? "color-mix(in srgb, var(--brand) 45%, transparent)" : "var(--brand)";
          return (
            <g key={i} onMouseEnter={() => setHover(i)}>
              <rect x={i * 10} y={0} width={10} height={100} fill="transparent" />
              <rect x={i * 10 + 1.5} y={100 - h} width={7} height={h} rx={2} fill={v && !(soft && !isPeak) ? "url(#hourbar)" : fill}
                opacity={hover != null && hover !== i ? 0.6 : 1} />
              {now === i && (
                <rect x={i * 10 + 0.8} y={Math.min(100 - h, 97) - 0.8} width={8.4} height={Math.max(h, 3) + 0.8} rx={1.5}
                  fill="none" stroke="var(--now)" strokeWidth={1.4} vectorEffect="non-scaling-stroke" />
              )}
            </g>
          );
        })}
      </svg>
      <div className="relative mt-2 h-4 text-[12px] text-muted tabular">
        {[0, 6, 12, 18, 23].map((i) => (
          <span key={i} className="absolute -translate-x-1/2" style={{ left: `${((i + 0.5) / 24) * 100}%` }}>{cycleLabel(i)}</span>
        ))}
      </div>
    </div>
  );
}

/** Stacked daily bars (normal / purple / gold) with the average value as a line on the right axis. */
export function DayBars({ days, today }: { days: Day[]; today?: string }) {
  const [hover, setHover] = useState<number | null>(null);
  if (!days.length) return null;
  const maxC = Math.max(1, ...days.map((d) => d.catches));
  const maxV = Math.max(1, ...days.map((d) => d.value.avg));
  const n = days.length;
  const W = 100 * n;
  const H = 200;
  const bw = Math.min(64, 100 * 0.55);
  const y = (c: number) => (c / maxC) * (H - 8);
  const points = days
    .map((d, i) => (d.catches ? `${i * 100 + 50},${H - (d.value.avg / maxV) * (H - 8)}` : null))
    .filter(Boolean)
    .join(" ");
  const h = hover != null ? days[hover] : null;
  return (
    <div className="relative">
      <div className="flex gap-2 text-[12px]">
        <div className="flex w-8 flex-col justify-between text-right text-muted tabular" style={{ height: H }}>
          <span>{num(maxC)}</span><span>{num(Math.round(maxC / 2))}</span><span>0</span>
        </div>
        <div className="relative flex-1">
          {h && <Tooltip x={((hover! + 0.5) / n) * 100}
            text={`${shortDay(h.dayKey)} · ${h.catches} con (${h.gold} vàng, ${h.purple} tím, ${h.normal} thường) · ${xu(h.value.avg)}`} />}
          <svg viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" className="block w-full" style={{ height: H }}
            onMouseLeave={() => setHover(null)}>
            {[0, 0.5, 1].map((f) => (
              <line key={f} x1={0} x2={W} y1={H - f * (H - 8)} y2={H - f * (H - 8)} stroke="var(--border)"
                strokeDasharray={f ? "4 4" : undefined} vectorEffect="non-scaling-stroke" />
            ))}
            {days.map((d, i) => {
              const x = i * 100 + 50 - bw / 2;
              let top = H;
              const seg = (count: number, color: string) => {
                const hh = y(count);
                top -= hh;
                return count ? <rect x={x} y={top} width={bw} height={hh} fill={color} /> : null;
              };
              return (
                <g key={d.dayKey} onMouseEnter={() => setHover(i)} opacity={hover != null && hover !== i ? 0.6 : 1}>
                  <rect x={i * 100} y={0} width={100} height={H} fill="transparent" />
                  {seg(d.normal, "var(--normal)")}
                  {seg(d.purple, "var(--purple)")}
                  {seg(d.gold, "var(--gold)")}
                </g>
              );
            })}
            {points && <polyline points={points} fill="none" stroke="var(--gold)" strokeWidth={2} vectorEffect="non-scaling-stroke" />}
          </svg>
        </div>
        <div className="flex w-12 flex-col justify-between text-gold tabular" style={{ height: H }}>
          <span>{num(maxV)}</span><span>{num(Math.round(maxV / 2))}</span><span>0</span>
        </div>
      </div>
      <div className="mt-2 flex pl-10 pr-14 text-[12px] tabular">
        {days.map((d) => (
          <span key={d.dayKey} className={`flex-1 text-center ${d.dayKey === today ? "font-semibold text-brand" : "text-muted"}`}>
            {n > 16 ? shortDay(d.dayKey).slice(-5) : shortDay(d.dayKey)}
          </span>
        ))}
      </div>
    </div>
  );
}

export function Donut({ gold, purple, normal, size = 150 }: { gold: number; purple: number; normal: number; size?: number }) {
  const total = gold + purple + normal;
  const r = 40;
  const c = 2 * Math.PI * r;
  let offset = 0;
  const arc = (v: number, color: string) => {
    if (!v) return null;
    const len = (v / total) * c;
    const el = <circle key={color} cx={50} cy={50} r={r} fill="none" stroke={color} strokeWidth={13}
      strokeDasharray={`${len} ${c - len}`} strokeDashoffset={-offset} transform="rotate(-90 50 50)" />;
    offset += len;
    return el;
  };
  return (
    <div className="relative" style={{ width: size, height: size }}>
      <svg viewBox="0 0 100 100" width={size} height={size}>
        <circle cx={50} cy={50} r={r} fill="none" stroke="var(--surface2)" strokeWidth={13} />
        {total > 0 && [arc(gold, "var(--gold)"), arc(purple, "var(--purple)"), arc(normal, "var(--normal)")]}
      </svg>
      <div className="absolute inset-0 flex flex-col items-center justify-center">
        <span className="text-[24px] font-bold tabular">{num(total)}</span>
        <span className="text-[12px] text-ink2">con</span>
      </div>
    </div>
  );
}
