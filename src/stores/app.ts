import { create } from "zustand";
import { api, events } from "../services/ipc";
import type { CatchEvent, Images, Status, TodayView } from "../services/types";

export type Tab = "today" | "stats" | "sessions" | "settings";
export type Theme = "light" | "dark" | "system";

interface ToastMsg { id: number; text: string; action?: { label: string; run: () => void } }

/** A yes/no question before something that cannot be undone. */
export interface Confirm { title: string; body: string; action: string; run: () => Promise<void> }

interface AppState {
  tab: Tab;
  /** Manual session to show when switching to the Lượt câu tab. */
  focusManual: number | null;
  status: Status | null;
  images: Images | null;
  overlay: boolean;
  today: TodayView | null;
  /** Bumped on every catch or session change; pages refetch on change. */
  revision: number;
  lastCatch: CatchEvent | null;
  theme: Theme;
  navCollapsed: boolean;
  toasts: ToastMsg[];
  dialog: null | "open-session" | "close-session" | "price-mode";
  confirm: Confirm | null;
  ask: (c: Confirm | null) => void;
  setTab: (tab: Tab, focusManual?: number | null) => void;
  setTheme: (t: Theme) => void;
  toggleNav: () => void;
  openDialog: (d: AppState["dialog"]) => void;
  refreshToday: () => Promise<void>;
  bump: () => void;
  toast: (text: string, action?: ToastMsg["action"]) => void;
  dismiss: (id: number) => void;
}

const storedTheme = (localStorage.getItem("theme") as Theme | null) ?? "system";

export function applyTheme(t: Theme) {
  // The overlay always uses the dark tokens: it sits on a bright, busy game.
  const dark = document.documentElement.classList.contains("overlay-root") || t === "dark" || (t === "system" && matchMedia("(prefers-color-scheme: dark)").matches);
  document.documentElement.dataset.theme = dark ? "dark" : "light";
}
applyTheme(storedTheme);

let toastId = 0;

export const useApp = create<AppState>((set, get) => ({
  tab: "today",
  focusManual: null,
  status: null,
  images: null,
  overlay: false,
  today: null,
  revision: 0,
  lastCatch: null,
  theme: storedTheme,
  navCollapsed: localStorage.getItem("navCollapsed") === "1",
  toasts: [],
  dialog: null,
  confirm: null,
  ask: (confirm) => set({ confirm }),
  setTab: (tab, focusManual = null) => set({ tab, focusManual }),
  setTheme: (theme) => {
    localStorage.setItem("theme", theme);
    applyTheme(theme);
    set({ theme });
  },
  toggleNav: () => {
    const navCollapsed = !get().navCollapsed;
    localStorage.setItem("navCollapsed", navCollapsed ? "1" : "0");
    set({ navCollapsed });
  },
  openDialog: (dialog) => set({ dialog }),
  refreshToday: async () => {
    try {
      set({ today: await api.today() });
    } catch (e) {
      console.error(e);
    }
  },
  bump: () => {
    set({ revision: get().revision + 1 });
    void get().refreshToday();
  },
  toast: (text, action) => {
    const id = ++toastId;
    set({ toasts: [...get().toasts, { id, text, action }] });
    setTimeout(() => get().dismiss(id), 6000);
  },
  dismiss: (id) => set({ toasts: get().toasts.filter((t) => t.id !== id) }),
}));

/** Starts the status and catch subscriptions once; refreshes "today" every 30 s for the clock. */
let started = false;

export async function startLive() {
  if (started) return;
  started = true;
  const s = useApp.getState();
  api.status().then((status) => useApp.setState({ status })).catch((e) => console.error("status", e));
  api.imagesStatus().then((images) => useApp.setState({ images })).catch(console.error);
  await events.images((images) => useApp.setState({ images }));
  api.overlayVisible().then((overlay) => useApp.setState({ overlay })).catch(console.error);
  await events.overlayVisible((overlay) => useApp.setState({ overlay }));
  await s.refreshToday();
  await events.status((status) => useApp.setState({ status }));
  await events.catch((c) => {
    useApp.setState({ lastCatch: c });
    useApp.getState().bump();
  });
  await events.dataChanged(() => useApp.getState().bump());
  setInterval(() => void useApp.getState().refreshToday(), 30_000);
  matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => applyTheme(useApp.getState().theme));
}
