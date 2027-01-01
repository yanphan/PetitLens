// The only module allowed to call Tauri invoke/listen. The rest of the UI imports from here.
import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type {
  AutoSession, CatchEvent, Images, Manual, ManualDetail, StatsQuery, StatsView, Status, TodayView,
  UpdateInfo, UpdateProgress,
} from "./types";

export function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  return invoke<T>(command, args);
}

export function on<T>(event: string, handler: (payload: T) => void): Promise<UnlistenFn> {
  return listen<T>(event, (e) => handler(e.payload));
}

export const api = {
  status: () => call<Status>("status"),
  today: () => call<TodayView>("today_view"),
  stats: (query: StatsQuery) => call<StatsView>("stats_view", { query }),
  manualList: (limit = 100) => call<Manual[]>("manual_list", { limit }),
  manualDetail: (id: number) => call<ManualDetail | null>("manual_detail", { id }),
  manualStart: (label: string | null) => call<Manual>("manual_start", { label }),
  manualStop: () => call<Manual | null>("manual_stop"),
  autoSessions: (limit = 100) => call<AutoSession[]>("auto_sessions", { limit }),
  priceMode: () => call<string>("price_mode"),
  setPriceMode: (mode: string) => call<void>("set_price_mode", { mode }),
  imagesStatus: () => call<Images>("images_status"),
  imagesDownload: () => call<void>("images_download"),
  overlayVisible: () => call<boolean>("overlay_visible"),
  overlaySet: (visible: boolean) => call<void>("overlay_set", { visible }),
  overlayCollapse: (collapsed: boolean) => call<void>("overlay_collapse", { collapsed }),
  appVersion: () => getVersion(),
  deleteCatch: (id: number) => call<boolean>("delete_catch", { id }),
  deleteAutoSession: (id: number) => call<number>("delete_auto_session", { id }),
  deleteManual: (id: number) => call<boolean>("delete_manual", { id }),
  deleteAllFishing: () => call<void>("delete_all_fishing"),
  updateCheck: () => call<UpdateInfo | null>("update_check"),
  autostartEnabled: () => call<boolean>("autostart_enabled"),
  autostartSet: (enabled: boolean) => call<void>("autostart_set", { enabled }),
  updateInstall: () => call<void>("update_install"),
};

/** URL of a file in the installed image pack, e.g. `images/fish/41006.webp`. */
export const imageUrl = (rel: string) => `http://petimg.localhost/${rel}`;
export const fishImage = (itemId: number) => imageUrl(`images/fish/${itemId}.webp`);

/** Label of the window this page runs in: "main" or "overlay". */
export const windowLabel = () => getCurrentWindow().label;

export const events = {
  status: (handler: (s: Status) => void) => on<Status>("live://status", handler),
  catch: (handler: (c: CatchEvent) => void) => on<CatchEvent>("live://catch", handler),
  dataChanged: (handler: () => void) => on<null>("data://changed", handler),
  images: (handler: (i: Images) => void) => on<Images>("images://status", handler),
  overlayVisible: (handler: (visible: boolean) => void) => on<boolean>("overlay://visible", handler),
  updateProgress: (handler: (p: UpdateProgress) => void) => on<UpdateProgress>("update://progress", handler),
};

export const appWindow = {
  minimize: () => getCurrentWindow().minimize(),
  toggleMaximize: () => getCurrentWindow().toggleMaximize(),
  close: () => getCurrentWindow().close(),
  startDragging: () => getCurrentWindow().startDragging(),
};
