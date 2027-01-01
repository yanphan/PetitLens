// Fishing pieces used by several pages: fish avatar, metric card, catch rows, species tiles, tables.
import type { ReactNode } from "react";
import type { Catch, Quality, Species } from "../../services/types";
import { QUALITY_TEXT, clock, dayMonth, num, range, xu } from "../../lib/format";
import { FishPicture } from "./FishPicture";
import { cx } from "./kit";
import { IconTrash } from "./icons";

const AVATAR_BG: Record<Quality, string> = {
  gold: "bg-gradient-to-br from-gold-soft to-[color-mix(in_srgb,var(--gold)_22%,var(--surface))] ring-gold/45 shadow-[0_0_0_3px_color-mix(in_srgb,var(--gold)_12%,transparent)]",
  purple: "bg-gradient-to-br from-purple-soft to-[color-mix(in_srgb,var(--purple)_16%,var(--surface))] ring-purple/35",
  normal: "bg-gradient-to-br from-surface2 to-[color-mix(in_srgb,var(--sky)_10%,var(--surface2))] ring-line",
};
const Q_TEXT: Record<Quality, string> = { gold: "text-gold", purple: "text-purple", normal: "text-ink2" };

/** The fish's in-game icon on a tile tinted by its quality. */
export function FishAvatar({ itemId, quality, size = 40 }: { itemId: number; quality: Quality; size?: number }) {
  return (
    <span className={cx("flex shrink-0 items-center justify-center overflow-hidden rounded-[12px] ring-1", AVATAR_BG[quality])}
      style={{ width: Math.round(size * 1.3), height: size }}>
      <FishPicture itemId={itemId} fallbackSize={size * 0.5}
        className="h-full w-full object-contain p-[9%] drop-shadow-[0_1px_1px_rgba(0,0,0,.15)]" />
    </span>
  );
}

export function QualityText({ quality, className }: { quality: Quality; className?: string }) {
  return (
    <span className={cx("inline-flex items-center gap-1 text-[12px] font-medium", Q_TEXT[quality], className)}>
      <span className="size-1.5 rounded-full bg-current" />{QUALITY_TEXT[quality]}
    </span>
  );
}

export function MetricCard({ icon, label, value, unit, sub, right, accent }: {
  icon?: ReactNode; label: ReactNode; value: ReactNode; unit?: string; sub?: ReactNode; right?: ReactNode; accent?: string;
}) {
  return (
    <div className="min-w-0 rounded-card bg-surface p-4 shadow-card ring-1 ring-line/70">
      <div className="flex items-center gap-2.5 text-[13px] font-semibold text-ink2">
        {icon && <span className={cx("flex size-8 shrink-0 items-center justify-center rounded-[10px]", accent ?? "bg-brand-soft text-brand")}>{icon}</span>}
        <span className="min-w-0 flex-1 truncate">{label}</span>
        {right}
      </div>
      <div className="mt-3 flex items-baseline gap-1 leading-none tabular">
        <span className="whitespace-nowrap text-[30px] font-extrabold tracking-tight">{value}</span>
        {unit && <span className="whitespace-nowrap text-[13px] font-medium text-ink2">{unit}</span>}
      </div>
      {sub && <div className="mt-2 text-[12px] text-muted">{sub}</div>}
    </div>
  );
}

export function CatchRows({ catches, newestId }: { catches: Catch[]; newestId?: number | null }) {
  return (
    <ul className="-mx-2 flex flex-col">
      {catches.map((c) => (
        <li key={c.id} className={cx("flex items-center gap-3 rounded-[14px] px-2 py-2 hover:bg-surface2/70", c.id === newestId && "row-new")}>
          <FishAvatar itemId={c.itemId} quality={c.quality} size={42} />
          <div className="min-w-0 flex-1">
            <p className="truncate text-[14px] font-semibold leading-5" title={c.name}>{c.name}</p>
            <p className="flex items-center gap-2 text-[12px] text-muted">
              <QualityText quality={c.quality} />
              <span className="tabular">{range(c.priceMin, c.priceMax)} Xu</span>
            </p>
          </div>
          <span className="rounded-full bg-surface2 px-2 py-0.5 text-[12px] text-ink2 tabular">{clock(c.at)}</span>
        </li>
      ))}
    </ul>
  );
}

export function SpeciesTiles({ species, more }: { species: Species[]; more: number }) {
  return (
    <div className="grid grid-cols-[repeat(auto-fill,minmax(150px,1fr))] gap-3">
      {species.map((s) => (
        <div key={s.itemId} className="flex items-center gap-3 rounded-[14px] bg-surface2/70 p-3 ring-1 ring-line/50 transition hover:-translate-y-0.5 hover:bg-surface">
          <FishAvatar itemId={s.itemId} quality={s.quality} size={44} />
          <div className="min-w-0 flex-1">
            <p className="truncate text-[13px] font-semibold" title={s.name}>{s.name}</p>
            <p className="text-[12px] text-muted tabular"><span className="text-[15px] font-bold text-ink">×{s.catches}</span></p>
          </div>
        </div>
      ))}
      {more > 0 && (
        <div className="flex items-center justify-center rounded-[14px] border-2 border-dashed border-line p-3 text-[12px] text-muted">
          + {more} loài khác
        </div>
      )}
    </div>
  );
}

export const Th = ({ children, right, className }: { children?: ReactNode; right?: boolean; className?: string }) => (
  <th className={cx("border-b border-line px-3 pb-2 text-[11px] font-semibold uppercase tracking-wide text-muted", right ? "text-right" : "text-left", className)}>{children}</th>
);
export const Td = ({ children, right, className }: { children?: ReactNode; right?: boolean; className?: string }) => (
  <td className={cx("border-b border-line-soft px-3 py-2 text-[13px] tabular", right && "text-right", className)}>{children}</td>
);

export function FishCell({ itemId, quality, name }: { itemId: number; quality: Quality; name: string }) {
  return (
    <span className="flex items-center gap-2.5">
      <FishAvatar itemId={itemId} quality={quality} size={30} />
      <span className="truncate font-semibold">{name}</span>
    </span>
  );
}

export function CatchTable({ catches, withDay = false, showManual = false, onDelete }:
  { catches: Catch[]; withDay?: boolean; showManual?: boolean; onDelete?: (c: Catch) => void }) {
  return (
    <table className="w-full border-separate border-spacing-0">
      <thead><tr><Th>{withDay ? "Thời gian" : "Giờ"}</Th><Th>Loài</Th><Th>Phẩm chất</Th><Th right>Giá</Th>
        {withDay && <Th right>Lượt tự động</Th>}{showManual && <Th>Lượt câu</Th>}{onDelete && <Th className="w-10" />}</tr></thead>
      <tbody>
        {catches.map((c) => (
          <tr key={c.id} className="group hover:bg-surface2/50">
            <Td className="whitespace-nowrap text-ink2">{withDay ? `${dayMonth(c.at)} ${clock(c.at)}` : clock(c.at)}</Td>
            <Td><FishCell itemId={c.itemId} quality={c.quality} name={c.name} /></Td>
            <Td><QualityText quality={c.quality} /></Td>
            <Td right className="whitespace-nowrap">{range(c.priceMin, c.priceMax)} Xu</Td>
            {withDay && <Td right className="text-muted">#{c.sessionId}</Td>}
            {showManual && <Td className="text-muted">{c.manual ?? "—"}</Td>}
            {onDelete && <Td right className="py-1"><DeleteButton title="Xóa con cá này" onClick={() => onDelete(c)} /></Td>}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

export function SpeciesTable({ species }: { species: Species[] }) {
  return (
    <table className="w-full border-separate border-spacing-0">
      <thead><tr><Th>Loài</Th><Th>Phẩm chất</Th><Th right>Số con</Th><Th right>Giá</Th></tr></thead>
      <tbody>
        {species.map((s) => (
          <tr key={s.itemId} className="hover:bg-surface2/50">
            <Td><FishCell itemId={s.itemId} quality={s.quality} name={s.name} /></Td>
            <Td><QualityText quality={s.quality} /></Td>
            <Td right className="font-semibold">{num(s.catches)}</Td>
            <Td right className="whitespace-nowrap">{range(s.value.min, s.value.max)} Xu</Td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

export const xuShort = xu;

/** Small trash button for a table row. */
export function DeleteButton({ onClick, title = "Xóa" }: { onClick: () => void; title?: string }) {
  return (
    <button title={title} aria-label={title} onClick={onClick}
      className="rounded-[8px] p-1.5 text-muted opacity-0 transition hover:bg-danger-soft hover:text-danger focus-visible:opacity-100 group-hover:opacity-100">
      <IconTrash size={15} />
    </button>
  );
}
