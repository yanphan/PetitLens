// Vietnamese number, time and price-mode text.

const nf = new Intl.NumberFormat("vi-VN");
const nf1 = new Intl.NumberFormat("vi-VN", { minimumFractionDigits: 1, maximumFractionDigits: 1 });

export const num = (n: number) => nf.format(n);
export const num1 = (n: number) => nf1.format(n);
export const xu = (n: number) => `${nf.format(n)} Xu`;
export const range = (a: number, b: number) => (a === b ? nf.format(a) : `${nf.format(a)} – ${nf.format(b)}`);

const pad = (n: number) => String(n).padStart(2, "0");

export function clock(ms: number): string {
  const d = new Date(ms);
  return `${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

export function dayMonth(ms: number): string {
  const d = new Date(ms);
  return `${pad(d.getDate())}/${pad(d.getMonth() + 1)}`;
}

const WEEKDAYS = ["Chủ Nhật", "Thứ Hai", "Thứ Ba", "Thứ Tư", "Thứ Năm", "Thứ Sáu", "Thứ Bảy"];
const SHORT_WEEKDAYS = ["CN", "T2", "T3", "T4", "T5", "T6", "T7"];

/** `2026-12-30` → Date at local noon (safe for weekday maths). */
export function dayDate(dayKey: string): Date {
  const [y, m, d] = dayKey.split("-").map(Number);
  return new Date(y, m - 1, d, 12);
}

export const weekday = (dayKey: string) => WEEKDAYS[dayDate(dayKey).getDay()];
export const shortDay = (dayKey: string) => {
  const d = dayDate(dayKey);
  return `${SHORT_WEEKDAYS[d.getDay()]} ${pad(d.getDate())}/${pad(d.getMonth() + 1)}`;
};
export const dayKeyText = (dayKey: string) => {
  const d = dayDate(dayKey);
  return `${pad(d.getDate())}/${pad(d.getMonth() + 1)}`;
};

/** "1 giờ 05 phút", "46 phút", "30 giây". */
export function duration(ms: number): string {
  const totalMin = Math.floor(ms / 60000);
  if (totalMin < 1) return `${Math.max(0, Math.round(ms / 1000))} giây`;
  const h = Math.floor(totalMin / 60);
  const m = totalMin % 60;
  return h ? `${h} giờ ${pad(m)} phút` : `${m} phút`;
}

export const QUALITY_TEXT = { gold: "Vàng", purple: "Tím", normal: "Thường" } as const;

export interface ModeParts { soup: boolean; level: "1.1" | "1.15" | "1.2"; normalOnly: boolean }

export function parseMode(mode: string): ModeParts {
  const m = /^soup-(1\.1|1\.15|1\.2)(-normal)?$/.exec(mode);
  if (!m) return { soup: false, level: "1.2", normalOnly: false };
  return { soup: true, level: m[1] as ModeParts["level"], normalOnly: !!m[2] };
}

export function modeString(p: ModeParts): string {
  return p.soup ? `soup-${p.level}${p.normalOnly ? "-normal" : ""}` : "raw";
}

/** "Bán sống", "Súp ×1,2", "Súp ×1,2 · chỉ cá thường". */
export function modeText(mode: string, long = false): string {
  const p = parseMode(mode);
  if (!p.soup) return "Bán sống";
  const base = `${long ? "Nấu súp" : "Súp"} ×${p.level.replace(".", ",")}`;
  return p.normalOnly ? `${base} · chỉ cá thường` : base;
}

/** Percent change, `null` when there is nothing to compare with. */
export function change(now: number, before: number | null | undefined): number | null {
  if (before == null || before === 0) return null;
  return Math.round(((now - before) / before) * 100);
}
