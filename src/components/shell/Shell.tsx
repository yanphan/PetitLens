// App frame: custom title bar, left navigation, page header and toasts.
import { useEffect, useState, type ReactNode } from "react";
import { api, appWindow } from "../../services/ipc";
import { useApp, type Tab } from "../../stores/app";
import { duration } from "../../lib/format";
import type { Status } from "../../services/types";
import { Button, Pill, cx } from "../ui/kit";
import { UpdateChip } from "../../features/update/Update";
import {
  IconChart, IconChevronsLeft, IconChevronsRight, IconClose, IconFlag, IconGear, IconMax, IconMin, IconSun, Logo,
} from "../ui/icons";

export function TitleBar() {
  return (
    <header data-tauri-drag-region className="flex h-9 shrink-0 items-center bg-bg pl-3">
      <div data-tauri-drag-region className="flex flex-1 items-center gap-2 text-[13px] font-bold text-ink">
        <Logo size={20} />
        <span data-tauri-drag-region>PetitLens</span>
      </div>
      {[
        { icon: <IconMin size={16} />, run: appWindow.minimize, label: "Thu nhỏ" },
        { icon: <IconMax size={14} />, run: appWindow.toggleMaximize, label: "Phóng to" },
        { icon: <IconClose size={16} />, run: appWindow.close, label: "Đóng (vẫn chạy ở khay)", danger: true },
      ].map((b) => (
        <button key={b.label} title={b.label} aria-label={b.label} onClick={() => void b.run()}
          className={cx("flex h-9 w-11 items-center justify-center text-ink2 hover:bg-surface2",
            b.danger && "hover:bg-danger hover:text-white")}>
          {b.icon}
        </button>
      ))}
    </header>
  );
}

const NAV: { tab: Tab; label: string; icon: (p: { size?: number }) => ReactNode }[] = [
  { tab: "today", label: "Hôm nay", icon: IconSun },
  { tab: "stats", label: "Thống kê", icon: IconChart },
  { tab: "sessions", label: "Lượt câu", icon: IconFlag },
];

function useNarrow() {
  const [narrow, setNarrow] = useState(() => innerWidth < 1080);
  useEffect(() => {
    const on = () => setNarrow(innerWidth < 1080);
    addEventListener("resize", on);
    return () => removeEventListener("resize", on);
  }, []);
  return narrow;
}

export function Nav() {
  const { tab, setTab, navCollapsed, toggleNav, today } = useApp();
  const narrow = useNarrow();
  const collapsed = navCollapsed || narrow;
  const item = (t: Tab, label: string, Icon: (p: { size?: number }) => ReactNode, badge = false) => (
    <button key={t} onClick={() => setTab(t)} title={collapsed ? label : undefined}
      className={cx("relative flex h-11 items-center gap-3 rounded-[13px] px-3 text-[14px] transition",
        tab === t ? "bg-brand font-semibold text-on-brand shadow-[inset_0_-2px_0_rgba(0,0,0,.15),0_4px_10px_-4px_color-mix(in_srgb,var(--brand)_70%,transparent)]" : "text-ink2 hover:bg-surface hover:text-ink",
        collapsed && "justify-center px-0")}>
      <span className="relative">
        <Icon size={19} />
        {badge && <span className="absolute -right-1 -top-0.5 size-2.5 rounded-full bg-success ring-2 ring-bg" />}
      </span>
      {!collapsed && label}
    </button>
  );
  return (
    <nav className={cx("flex shrink-0 flex-col gap-1.5 bg-bg px-3 py-3", collapsed ? "w-[68px]" : "w-[208px]")}>
      {NAV.map((n) => item(n.tab, n.label, n.icon, n.tab === "sessions" && !!today?.manual))}
      <div className="flex-1" />
      {item("settings", "Cài đặt", IconGear)}
      {!narrow && (
        <button onClick={toggleNav} className={cx("mt-1 flex h-8 items-center gap-1 px-3 text-[12px] text-muted hover:text-ink", collapsed && "justify-center px-0")}>
          {collapsed ? <IconChevronsRight size={14} /> : <><IconChevronsLeft size={14} /> Thu gọn</>}
        </button>
      )}
    </nav>
  );
}

export function statusInfo(s: Status | null): { tone: "success" | "warning" | "danger" | "muted"; text: string } {
  if (!s) return { tone: "muted", text: "Đang khởi động" };
  switch (s.state) {
    case "watching":
      return s.foreground ? { tone: "success", text: "Đang đếm cá" } : { tone: "success", text: "Game ở phía sau, vẫn đang đếm" };
    case "minimized":
      return { tone: "warning", text: "Game đang thu nhỏ, tạm dừng" };
    case "no_game":
      return { tone: "muted", text: "Chưa thấy game" };
    case "error":
      return { tone: "danger", text: "Không đọc được màn hình" };
    default:
      return { tone: "muted", text: "Đang khởi động" };
  }
}

export function PageHeader({ title }: { title: string }) {
  const { status, today, setTab, overlay } = useApp();
  const info = statusInfo(status);
  const m = today?.manual;
  return (
    <div className="flex h-[64px] shrink-0 items-center gap-3 px-8">
      <h1 className="text-[26px] font-extrabold tracking-tight">{title}</h1>
      <Pill tone={info.tone} dot>{info.text}</Pill>
      <div className="flex-1" />
      <UpdateChip />
      {m && (
        <button onClick={() => setTab("sessions", m.id)}
          className="flex h-[30px] items-center gap-1.5 rounded-full bg-surface px-3 text-[13px] font-medium shadow-card ring-1 ring-line/70 hover:ring-brand">
          <IconFlag size={13} /> {m.label} · {m.summary.catches} con · {duration(m.durationMs)}
        </button>
      )}
      {status?.state === "watching" && (
        <span className="text-[13px] text-ink2">{status.windowed ? "Game: Cửa sổ" : "Game: Toàn màn hình"}</span>
      )}
      {status?.uid && <span className="text-[13px] text-ink2">UID ···{status.uid.slice(-3)}</span>}
      <button onClick={() => void api.overlaySet(!overlay)} title="Cửa sổ nhỏ luôn nằm trên game"
        className={cx("flex h-[30px] items-center gap-1.5 rounded-full px-3 text-[13px] font-medium ring-1 transition",
          overlay ? "bg-brand text-on-brand ring-brand" : "bg-surface text-ink2 shadow-card ring-line/70 hover:text-ink hover:ring-brand")}>
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round"><rect x="3" y="4" width="18" height="16" rx="2" /><rect x="12" y="7" width="6" height="5" rx="1" fill="currentColor" /></svg>
        Mini Overlay
      </button>
    </div>
  );
}

const MB = 1024 * 1024;

/** Slim strip under the page header while the image pack is missing, downloading or failed. */
export function ImagesStrip() {
  const images = useApp((s) => s.images);
  if (!images || images.state === "ready" || images.state === "unavailable") return null;
  const pct = images.total ? Math.min(100, Math.round((images.done / images.total) * 100)) : 0;
  const text = images.state === "error"
    ? `Chưa tải được hình cá: ${images.error ?? "lỗi không rõ"}`
    : images.state === "missing"
      ? `Chưa có hình cá (gói ${(images.size / MB).toFixed(1)} MB)`
      : images.stage === "extract" ? `Đang giải nén hình cá… ${pct}%`
        : images.stage === "verify" ? "Đang kiểm tra hình cá…"
          : `Đang tải hình cá… ${(images.done / MB).toFixed(1)} / ${(images.total / MB).toFixed(1)} MB`;
  return (
    <div className={cx("mx-8 mb-3 flex h-10 shrink-0 items-center gap-3 rounded-[14px] px-4 text-[13px] ring-1",
      images.state === "error" ? "bg-warning-soft text-warning ring-warning/30" : "bg-surface text-ink2 ring-line/70")}>
      <span className="truncate">{text}</span>
      {images.state === "downloading" && (
        <div className="h-1.5 w-48 shrink-0 overflow-hidden rounded-full bg-surface2"><div className="h-full rounded-full bg-brand transition-all" style={{ width: `${pct}%` }} /></div>
      )}
      <span className="flex-1" />
      {(images.state === "error" || images.state === "missing") && (
        <Button size="sm" variant="primary" onClick={() => void api.imagesDownload()}>{images.state === "error" ? "Thử lại" : "Tải ngay"}</Button>
      )}
    </div>
  );
}

export function Toasts() {
  const { toasts, dismiss } = useApp();
  return (
    <div className="pointer-events-none fixed bottom-5 right-5 z-50 flex flex-col gap-2">
      {toasts.map((t) => (
        <div key={t.id} className="toast-in pointer-events-auto flex min-w-[320px] items-center gap-3 rounded-card bg-tooltip px-4 py-3 text-[13px] text-white shadow-xl">
          <span className="flex size-5 items-center justify-center rounded-full bg-success text-[11px]">✓</span>
          <span className="flex-1">{t.text}</span>
          {t.action && (
            <Button size="sm" variant="ghost" className="bg-white/10 text-white hover:bg-white/20 hover:text-white"
              onClick={() => { t.action!.run(); dismiss(t.id); }}>
              {t.action.label}
            </Button>
          )}
        </div>
      ))}
    </div>
  );
}
