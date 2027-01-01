import { create } from "zustand";
import { api, events } from "../services/ipc";
import type { UpdateInfo, UpdateProgress } from "../services/types";

const AUTO_KEY = "updateAutoCheck";
const EVERY_MS = 6 * 60 * 60 * 1000;

export type UpdateState = "idle" | "checking" | "none" | "available" | "installing" | "error";

interface Update {
  state: UpdateState;
  info: UpdateInfo | null;
  progress: UpdateProgress | null;
  error: string | null;
  /** The "Có bản mới" dialog. */
  open: boolean;
  auto: boolean;
  version: string;
  check: (manual: boolean) => Promise<void>;
  install: () => Promise<void>;
  setOpen: (open: boolean) => void;
  setAuto: (auto: boolean) => void;
}

export const useUpdate = create<Update>((set, get) => ({
  state: "idle",
  info: null,
  progress: null,
  error: null,
  open: false,
  auto: localStorage.getItem(AUTO_KEY) !== "0",
  version: "",
  check: async (manual) => {
    if (get().state === "checking" || get().state === "installing") return;
    set({ state: "checking", error: null });
    try {
      const info = await api.updateCheck();
      // An automatic check opens the dialog only for a version not shown yet this run.
      const fresh = info !== null && info.version !== get().info?.version;
      set({ state: info ? "available" : "none", info, open: info !== null && (manual || fresh) ? true : get().open });
    } catch (e) {
      // Offline or no release yet: an automatic check stays quiet.
      set({ state: manual ? "error" : get().info ? "available" : "idle", error: String(e) });
    }
  },
  install: async () => {
    set({ state: "installing", progress: null, error: null });
    try {
      await api.updateInstall(); // on success the installer closes the app
    } catch (e) {
      set({ state: "error", error: String(e) });
    }
  },
  setOpen: (open) => set({ open }),
  setAuto: (auto) => {
    localStorage.setItem(AUTO_KEY, auto ? "1" : "0");
    set({ auto });
  },
}));

let started = false;

/** Reads the app version, listens for download progress and checks now and every 6 hours. */
export async function startUpdates() {
  if (started) return;
  started = true;
  api.appVersion().then((version) => useUpdate.setState({ version })).catch(console.error);
  await events.updateProgress((progress) => useUpdate.setState({ progress }));
  const auto = () => { if (useUpdate.getState().auto) void useUpdate.getState().check(false); };
  setTimeout(auto, 5_000);
  setInterval(auto, EVERY_MS);
}
