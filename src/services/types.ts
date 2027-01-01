// Shapes returned by the Rust commands (petitlens_app::views, serde camelCase).

export type Quality = "gold" | "purple" | "normal";

export interface Amounts { min: number; avg: number; max: number }

export interface Summary {
  catches: number; gold: number; purple: number; normal: number;
  species: number; sessions: number; activeSecs: number; fishPerHour: number | null;
}

export interface Value { value: Amounts; raw: Amounts; pots: number; soldRaw: number; mode: string }

export interface Catch {
  id: number; at: number; dayKey: string; sessionId: number; itemId: number;
  name: string; quality: Quality; priceMin: number; priceMax: number; manual: string | null;
}

export interface Species {
  itemId: number; name: string; quality: Quality; catches: number; value: Amounts; fishSoup: boolean;
}

export interface Manual {
  id: number; label: string; dayKey: string; startedAt: number; endsBy: number; endedAt: number | null;
  state: "open" | "user" | "day_end"; durationMs: number; summary: Summary; value: Value;
  fishPerWallHour: number | null; recent: Catch[];
}

export interface TodayView {
  dayKey: string; dayStart: number; dayEnd: number; now: number; summary: Summary; value: Value;
  yesterdayCatches: number; byHour: number[]; topSpecies: Species[]; speciesTotal: number;
  recent: Catch[]; manual: Manual | null; lastManual: Manual | null;
}

export interface Day {
  dayKey: string; catches: number; gold: number; purple: number; normal: number; value: Amounts; activeSecs: number;
}

export interface StatsView {
  from: number | null; to: number | null; summary: Summary; value: Value;
  previous: Summary | null; previousValue: Amounts | null; newSpecies: number;
  byDay: Day[]; byHour: number[]; species: Species[]; catches: Catch[];
}

export interface StatsQuery {
  from?: number | null; to?: number | null; manualId?: number | null; sessionId?: number | null;
  mode?: string | null; catchLimit?: number | null;
}

export interface AutoSession {
  id: number; dayKey: string; startedAt: number; endedAt: number; activeSecs: number; catches: number; minValue: number;
}

export interface ManualDetail { session: Manual; stats: StatsView; shareText: string }

export type LiveState = "starting" | "no_game" | "watching" | "minimized" | "error";

export interface Status {
  state: LiveState; foreground: boolean; windowed: boolean; width: number; height: number;
  message: string | null; uid: string | null;
}

export interface CatchEvent { id: number; itemId: number; name: string; quality: Quality; at: number; foreground: boolean }

/** A newer version on GitHub Releases. */
export interface UpdateInfo {
  version: string;
  current: string;
  notes: string | null;
  /** YYYY-MM-DD */
  date: string | null;
}

export interface UpdateProgress { done: number; total: number | null }

export interface Images {
  state: "missing" | "downloading" | "ready" | "error" | "unavailable";
  stage: "download" | "verify" | "extract" | null;
  done: number; total: number; size: number; version: number; error: string | null;
}
