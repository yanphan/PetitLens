// Mini Overlay: a small always-on-top window over the game. It shows one of three views:
// the open lượt câu, the latest automatic lượt, or today. By default it follows the open lượt câu,
// else the latest automatic lượt; a tab the user clicks is remembered.
import { useEffect, useState } from "react";
import { api } from "../../services/ipc";
import { applyTheme, startLive, useApp } from "../../stores/app";
import { clock, duration, num, num1, range } from "../../lib/format";
import type { AutoSession, StatsView } from "../../services/types";
import { IconClose } from "../../components/ui/icons";
import { cx } from "../../components/ui/kit";
import { FishAvatar } from "../../components/ui/fishing";

export const OPACITY_KEY = "overlayOpacity";
export const readOpacity = () => Number(localStorage.getItem(OPACITY_KEY) ?? 88);

type View = "manual" | "current" | "today";
type Pref = View | "auto";
const VIEW_KEY = "overlayView";
const TABS: { view: View; label: string }[] = [
  { view: "manual", label: "Lượt câu" },
  { view: "current", label: "Lượt hiện tại" },
  { view: "today", label: "Hôm nay" },
];
/** A gap longer than this ends an automatic lượt (same rule as the counter). */
const GAP_MS = 5 * 60_000;

/** Remounts its child when `value` changes, so the number bounces once. */
function Bump({ value, className }: { value: string; className?: string }) {
  return <span key={value} className={cx("pop inline-block", className)}>{value}</span>;
}

function Stat({ value, label, sub }: { value: string; label: string; sub?: string }) {
  return (
    <div className="min-w-0">
      <Bump value={value} className="text-[21px] font-extrabold leading-none tracking-tight tabular" />
      <p className="mt-1 truncate text-[11px] text-white/55">{label}{sub && <span className="text-white/35"> · {sub}</span>}</p>
    </div>
  );
}

export default function Overlay() {
  const { today, status, lastCatch, revision, theme } = useApp();
  const [opacity, setOpacity] = useState(readOpacity);
  const [collapsed, setCollapsed] = useState(() => localStorage.getItem("overlayCollapsed") === "1");
  const [pref, setPref] = useState<Pref>(() => (localStorage.getItem(VIEW_KEY) as Pref | null) ?? "auto");
  const [view, setView] = useState<StatsView | null>(null);
  const [autoId, setAutoId] = useState<number | null>(null);
  const [prev, setPrev] = useState<AutoSession | null>(null);

  useEffect(() => {
    document.documentElement.classList.add("overlay-root");
    applyTheme(theme);
    void startLive();
    const onStorage = (e: StorageEvent) => e.key === OPACITY_KEY && setOpacity(readOpacity());
    addEventListener("storage", onStorage);
    return () => removeEventListener("storage", onStorage);
  }, [theme]);
  useEffect(() => {
    localStorage.setItem("overlayCollapsed", collapsed ? "1" : "0");
    void api.overlayCollapse(collapsed);
  }, [collapsed]);

  const manual = today?.manual ?? null;
  const want: View = pref === "auto" ? (manual ? "manual" : "current") : pref;
  const shown: View = want === "manual" && !manual ? "current" : want;

  useEffect(() => {
    if (!today) return;
    let gone = false;
    (async () => {
      let query;
      if (shown === "manual" && manual) query = { manualId: manual.id };
      else if (shown === "today") query = { from: today.dayStart, to: today.dayEnd };
      else {
        const latest = (await api.autoSessions(1))[0];
        if (gone) return;
        // Only a lượt whose last catch is under 5 minutes old is current; an ended one shows as empty.
        const live = latest && today.now - latest.endedAt < GAP_MS ? latest : null;
        setAutoId(live?.id ?? null);
        setPrev(live ? null : latest ?? null);
        if (!live) { setView(null); return; }
        query = { sessionId: latest.id };
      }
      const v = await api.stats({ ...query, catchLimit: 3 });
      if (!gone) setView(v);
    })().catch(console.error);
    return () => { gone = true; };
  }, [shown, manual?.id, revision, today]);

  const pick = (v: View) => { setPref(v); localStorage.setItem(VIEW_KEY, v); };

  const s = view?.summary;
  const val = view?.value.value;
  const recent = view?.catches ?? [];
  const state = status?.state;
  const dot = state === "watching" ? "bg-[#52c58a]" : state === "minimized" ? "bg-[#f0aa45]" : state === "error" ? "bg-[#f2826d]" : "bg-[#6f7c8d]";
  const total = s ? s.gold + s.purple + s.normal : 0;
  const lastAt = recent[0]?.at;
  const fishing = !!lastAt && !!today && today.now - lastAt < GAP_MS;

  const perHour = shown === "manual" ? manual?.fishPerWallHour : s?.fishPerHour;
  const time = shown === "manual" && manual ? duration(manual.durationMs) : duration((s?.activeSecs ?? 0) * 1000);
  const timeLabel = shown === "manual" ? "đã chạy" : "thời gian câu";
  const title = shown === "manual" && manual ? manual.label
    : shown === "today" ? "Hôm nay"
      : autoId != null ? `Lượt tự động #${autoId}` : "Chưa có lượt đang câu";
  const subtitle = shown === "manual" && manual ? `từ ${clock(manual.startedAt)} · tự kết thúc 06:00`
    : shown === "current" ? (autoId == null ? "câu con tiếp theo để mở lượt mới" : "đang câu")
      : `${s?.sessions ?? 0} lượt tự động`;

  const alert = state === "minimized" ? "game thu nhỏ, tạm dừng đếm"
    : state === "no_game" ? "chưa thấy game"
      : state === "error" ? "không đọc được màn hình game" : null;

  return (
    <div className="flex h-full flex-col overflow-hidden rounded-[14px] text-[#f2ece2] ring-1 ring-white/10"
      style={{ background: `linear-gradient(160deg, rgba(22, 44, 58, ${opacity / 100}), rgba(15, 22, 32, ${opacity / 100}))` }}>
      <header data-tauri-drag-region className="flex h-[34px] shrink-0 items-center gap-1.5 pl-3 pr-1">
        <span data-tauri-drag-region className={cx("size-2 shrink-0 rounded-full", dot, state === "watching" && "animate-pulse")} />
        {collapsed ? (
          <span data-tauri-drag-region className="flex min-w-0 flex-1 items-baseline gap-2">
            <b data-tauri-drag-region className="truncate text-[13px]">{title}</b>
            {s && <span data-tauri-drag-region className="shrink-0 text-[12px] text-white/60 tabular">{num(s.catches)} con · {num(val?.avg ?? 0)} Xu</span>}
          </span>
        ) : (
          <div data-tauri-drag-region className="flex min-w-0 flex-1 gap-0.5">
            {TABS.map((t) => (
              <button key={t.view} onClick={() => pick(t.view)} disabled={t.view === "manual" && !manual}
                title={t.view === "manual" && !manual ? "Chưa có lượt câu nào đang mở" : undefined}
                className={cx("h-6 rounded-full px-2.5 text-[12px] whitespace-nowrap transition",
                  shown === t.view ? "bg-white/15 font-bold text-white" : "text-white/55 hover:bg-white/[.07] hover:text-white",
                  "disabled:pointer-events-none disabled:opacity-30")}>
                {t.label}
              </button>
            ))}
          </div>
        )}
        <button title={collapsed ? "Mở rộng" : "Thu gọn"} onClick={() => setCollapsed(!collapsed)}
          className="flex size-6 shrink-0 items-center justify-center rounded-[6px] text-[10px] text-white/60 hover:bg-white/10 hover:text-white">
          {collapsed ? "▲" : "▼"}
        </button>
        <button title="Tắt Mini Overlay" onClick={() => void api.overlaySet(false)}
          className="flex size-6 shrink-0 items-center justify-center rounded-[6px] text-white/60 hover:bg-white/10 hover:text-white">
          <IconClose size={13} />
        </button>
      </header>

      {!collapsed && (
        <div className="flex min-h-0 flex-1 flex-col border-t border-white/[.07] px-3.5 pb-2.5 pt-2">
          <p className="flex shrink-0 items-baseline gap-1.5 truncate text-[12px]">
            <b className="truncate text-white/90">{title}</b>
            {alert
              ? <span className="truncate font-semibold text-[#f0aa45]">· {alert}</span>
              : <span className={cx("truncate", shown === "current" && fishing ? "text-[#7de0b0]" : "text-white/45")}>· {subtitle}</span>}
          </p>

          <div className="mt-2 grid grid-cols-[1fr_1.35fr_1fr_1.1fr] gap-2">
            <Stat value={num(s?.catches ?? 0)} label="con" />
            <Stat value={num(val?.avg ?? 0)} label="Xu" sub={val && val.max > 0 ? range(val.min, val.max) : undefined} />
            <Stat value={perHour != null ? num1(perHour) : "–"} label={shown === "manual" ? "con/giờ" : "con/giờ câu"} />
            <Stat value={time} label={timeLabel} />
          </div>

          <div className="mt-2 flex items-center gap-2.5 text-[11px] text-white/60 tabular">
            <span className="flex items-center gap-1"><span className="size-1.5 rounded-full bg-[#f0b34c]" />{s?.gold ?? 0} vàng</span>
            <span className="flex items-center gap-1"><span className="size-1.5 rounded-full bg-[#ad8cf5]" />{s?.purple ?? 0} tím</span>
            <span className="flex items-center gap-1"><span className="size-1.5 rounded-full bg-[#93a3b8]" />{s?.normal ?? 0} thường</span>
            <div className="flex h-1 flex-1 gap-[2px] overflow-hidden rounded-full bg-white/10">
              {total > 0 && <>
                {s!.gold > 0 && <div className="bg-[#f0b34c]" style={{ flex: s!.gold }} />}
                {s!.purple > 0 && <div className="bg-[#ad8cf5]" style={{ flex: s!.purple }} />}
                {s!.normal > 0 && <div className="bg-[#93a3b8]" style={{ flex: s!.normal }} />}
              </>}
            </div>
          </div>

            <ul className="mt-1.5 flex flex-col">
              {recent.length === 0 && (
                <li className="py-1.5 text-[12px] leading-5 text-white/50">
                  {shown === "current" && prev
                    ? <>Lượt trước #{prev.id} ({clock(prev.startedAt)} – {clock(prev.endedAt)}, {num(prev.catches)} con) đã kết thúc vì nghỉ hơn 5 phút. Xem lại trong Thống kê.</>
                    : "Chưa có con nào. Câu được là hiện ở đây."}
                </li>
              )}
              {recent.map((c) => (
                <li key={c.id} className={cx("-mx-1.5 flex items-center gap-2 rounded-[8px] px-1.5 py-[3px] text-[12px]",
                  c.id === lastCatch?.id && "overlay-new")}>
                  <FishAvatar itemId={c.itemId} quality={c.quality} size={20} />
                  <span className={cx("min-w-0 flex-1 truncate font-medium",
                    c.quality === "gold" ? "text-[#f0b34c]" : c.quality === "purple" ? "text-[#c6b0fa]" : "")}>{c.name}</span>
                  <span className="text-white/45 tabular">{range(c.priceMin, c.priceMax)} Xu</span>
                  <span className="w-9 text-right text-white/45 tabular">{clock(c.at)}</span>
                </li>
              ))}
            </ul>
        </div>
      )}
    </div>
  );
}
