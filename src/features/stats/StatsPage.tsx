import { useEffect, useMemo, useRef, useState } from "react";
import { api } from "../../services/ipc";
import { useApp } from "../../stores/app";
import type { AutoSession, StatsView } from "../../services/types";
import { change, clock, dayKeyText, dayMonth, duration, modeString, modeText, num, num1, parseMode, range, xu, type ModeParts } from "../../lib/format";
import { Button, Card, CardTitle, Checkbox, Delta, Empty, Segmented, Select, cx } from "../../components/ui/kit";

/** A gap longer than this ends an automatic lượt (same rule as the counter). */
const GAP_MS = 5 * 60_000;
import { CatchRows, CatchTable, DeleteButton, FishCell, MetricCard, QualityText, Td, Th } from "../../components/ui/fishing";
import { askDeleteAuto, askDeleteCatch } from "../records";
import { DayBars, Donut, HourBars, cycleLabel } from "../../components/charts/charts";
import { IconClock, IconFish, IconSearch, IconTrend } from "../../components/ui/icons";
import { FishPicture } from "../../components/ui/FishPicture";

type Preset = "current" | "today" | "7d" | "30d" | "month" | "all";
const DAY = 86_400_000;
const PRESET_TEXT: Record<Preset, string> = { current: "Lượt hiện tại", today: "Hôm nay", "7d": "7 ngày", "30d": "30 ngày", month: "Tháng này", all: "Tất cả" };

function rangeFor(p: Preset, dayStart: number, dayEnd: number): { from: number | null; to: number | null } {
  switch (p) {
    case "today": return { from: dayStart, to: dayEnd };
    case "7d": return { from: dayStart - 6 * DAY, to: dayEnd };
    case "30d": return { from: dayStart - 29 * DAY, to: dayEnd };
    case "month": {
      const d = new Date(dayStart);
      return { from: new Date(d.getFullYear(), d.getMonth(), 1, 6).getTime(), to: dayEnd };
    }
    default: return { from: null, to: null };
  }
}

const autoText = (a: AutoSession) =>
  `#${a.id} · ${dayMonth(a.startedAt)} ${clock(a.startedAt)} – ${clock(a.endedAt)} · ${a.catches} con`;
const DOT = { gold: "bg-gold", purple: "bg-purple", normal: "bg-normal" } as const;

export default function StatsPage() {
  const { today, revision, lastCatch } = useApp();
  const [preset, setPreset] = useState<Preset>("current");
  const [sessionId, setSessionId] = useState<number | null>(null);
  const [autos, setAutos] = useState<AutoSession[]>([]);
  const [mode, setMode] = useState<ModeParts | null>(null);
  const [view, setView] = useState<StatsView | null>(null);
  const [search, setSearch] = useState("");
  const [splitQuality, setSplitQuality] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => { api.autoSessions(1000).then((a) => { autosLoaded.current = true; setAutos(a); }).catch(console.error); }, [revision]);
  /** Switches the range; a session picked from history comes along, otherwise the session filter is cleared. */
  const choose = (p: Preset, session: number | null = null) => { setPreset(p); setSessionId(session); };
  const autosLoaded = useRef(false);
  /** Session the stats are limited to: the latest one for "Lượt hiện tại"; `undefined` while it is not known yet. */
  const latestAuto = autos[0];
  /** The latest automatic lượt counts as current only while its last catch is under 5 minutes old. */
  const liveId = latestAuto && today && today.now - latestAuto.endedAt < GAP_MS ? latestAuto.id : -1;
  const active = preset === "current" ? (autosLoaded.current ? liveId : undefined) : sessionId;
  useEffect(() => { if (today && !mode) setMode(parseMode(today.value.mode)); }, [today, mode]);
  const dayStart = today?.dayStart;
  const dayEnd = today?.dayEnd;
  useEffect(() => {
    if (dayStart == null || dayEnd == null || !mode) return;
    const r = rangeFor(preset, dayStart, dayEnd);
    if (active === undefined) return;
    api.stats({ ...r, sessionId: active, mode: modeString(mode), catchLimit: 200 })
      .then((v) => { setView(v); setError(null); })
      .catch((e) => setError(String(e)));
  }, [preset, active, mode, dayStart, dayEnd, revision]);

  const inRange = useMemo(() => {
    if (dayStart == null || dayEnd == null) return [];
    const r = rangeFor(preset, dayStart, dayEnd);
    return autos.filter((a) => (r.from == null || a.startedAt >= r.from) && (r.to == null || a.startedAt < r.to));
  }, [autos, preset, dayStart, dayEnd]);
  const species = useMemo(() => (view?.species ?? []).filter((s) => s.name.toLowerCase().includes(search.toLowerCase())), [view, search]);
  if (error) return <Empty title="Không tải được thống kê">{error}</Empty>;
  if (!view || !mode || !today) return <Empty title="Đang tải…" />;
  const s = view.summary;
  const p = view.previous;
  const prevText = active != null ? undefined : `so với ${PRESET_TEXT[preset].toLowerCase()} trước`;
  const total = s.catches || 1;
  const soup = mode.soup;
  const maxSpecies = Math.max(1, ...view.species.map((x) => x.catches));
  const peak = view.byHour.indexOf(Math.max(...view.byHour));
  const latest = autos[0];
  const rangeText = preset === "current"
    ? latest
      ? liveId === latest.id
        ? `Lượt tự động #${latest.id} · từ ${clock(latest.startedAt)} · đang câu`
        : "chưa có lượt nào đang câu"
      : "chưa có lượt nào"
    : sessionId
    ? `Lượt tự động #${sessionId}`
    : view.from != null && view.to != null
      ? `${PRESET_TEXT[preset]} (${dayMonth(view.from)} – ${dayKeyText(today.dayKey)})`
      : "Tất cả";

  const qRow = (q: "gold" | "purple" | "normal", n: number, label: string) => (
    <tr key={q}>
      <Td><span className="flex items-center gap-2 font-semibold"><span className={cx("size-2 rounded-full", DOT[q])} />{label}</span></Td>
      <Td right>{num(n)}</Td>
      <Td right className="text-ink2">{Math.round((n / total) * 100)}%</Td>
    </tr>
  );

  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-wrap items-center gap-2 rounded-card bg-surface p-2 shadow-card ring-1 ring-line">
        <div>
          <Segmented value={preset} onChange={(p) => choose(p)} options={(Object.keys(PRESET_TEXT) as Preset[]).map((v) => ({ value: v, label: PRESET_TEXT[v] }))} />
        </div>
        {preset !== "current" && <Select className="w-[250px]" value={String(sessionId ?? "")} onChange={(v) => setSessionId(v ? Number(v) : null)}>
          <option value="">Mọi lượt tự động</option>
          {inRange.map((a) => <option key={a.id} value={a.id}>{autoText(a)}</option>)}
        </Select>}
        <Select className="w-[130px]" value={mode.soup ? mode.level : "raw"}
          onChange={(v) => setMode(v === "raw" ? { ...mode, soup: false } : { ...mode, soup: true, level: v as ModeParts["level"] })}>
          <option value="raw">Bán sống</option>
          <option value="1.1">Súp ×1,1</option>
          <option value="1.15">Súp ×1,15</option>
          <option value="1.2">Súp ×1,2</option>
        </Select>
        <div className={cx(!mode.soup && "pointer-events-none opacity-45")}>
          <Checkbox checked={mode.normalOnly} onChange={(normalOnly) => setMode({ ...mode, normalOnly })} label="Chỉ nấu cá thường" />
        </div>
      </div>
      <p className="-mt-3 text-[12px] text-muted">
        Ngày chơi tính từ 06:00 · Đang xem: {rangeText}
        {preset !== "current" && sessionId != null && <button className="ml-2 font-semibold text-brand hover:underline" onClick={() => setSessionId(null)}>Xem cả kỳ</button>}
        {preset !== "current" && sessionId != null && autos.some((a) => a.id === sessionId) && (
          <button className="ml-3 font-semibold text-danger hover:underline"
            onClick={() => askDeleteAuto(autos.find((a) => a.id === sessionId)!, () => setSessionId(null))}>Xóa lượt này</button>
        )}
      </p>

      {preset === "current" && liveId === -1 ? (
        <Card>
          <div className="flex flex-col items-center gap-2 py-10 text-center">
            <span className="bob flex h-12 items-center"><FishPicture itemId={41006} fallbackSize={34} className="h-12 opacity-50 grayscale-[.6]" /></span>
            <p className="text-[16px] font-bold">Chưa có lượt nào đang câu</p>
            <p className="max-w-[460px] text-[13px] text-ink2">
              Câu con tiếp theo là bắt đầu lượt mới.
              Nghỉ hơn 5 phút thì lượt kết thúc và trang này trống lại.
            </p>
            {latest && (
              <div className="mt-3 flex items-center gap-3 rounded-[14px] bg-surface2 px-4 py-3 text-left text-[13px] ring-1 ring-line/60">
                <span className="text-ink2">Lượt trước: <b className="text-ink">#{latest.id}</b> · {dayKeyText(latest.dayKey)} {clock(latest.startedAt)} – {clock(latest.endedAt)} · {num(latest.catches)} con</span>
                <Button size="md" variant="primary" onClick={() => choose("all", latest.id)}>Xem lượt này</Button>
                <Button size="md" onClick={() => choose("7d")}>Lịch sử các lượt</Button>
              </div>
            )}
          </div>
        </Card>
      ) : s.catches === 0 ? (
        <Card><Empty title="Chưa có cá trong khoảng này">Chọn khoảng thời gian khác để xem.</Empty></Card>
      ) : (
        <>
          <div className="grid grid-cols-5 gap-3">
            <MetricCard icon={<IconFish size={16} />} label="Số cá" value={num(s.catches)} unit="con" sub={<Delta pct={change(s.catches, p?.catches)} suffix={prevText} />} />
            <MetricCard icon={<span className="text-[11px] font-extrabold">Xu</span>} accent="bg-gold-soft text-gold" label="Tiền (trung bình)" value={num(view.value.value.avg)} unit="Xu"
              sub={<><Delta pct={change(view.value.value.avg, view.previousValue?.avg)} /> {range(view.value.value.min, view.value.value.max)}</>} />
            <MetricCard icon={<IconTrend size={16} />} accent="bg-coral-soft text-coral" label="Cá mỗi giờ" value={s.fishPerHour != null ? num1(s.fishPerHour) : "–"} unit="con/giờ"
              sub={<Delta pct={s.fishPerHour != null && p?.fishPerHour ? change(s.fishPerHour, p.fishPerHour) : null} suffix={prevText} />} />
            <MetricCard icon={<IconClock size={16} />} accent="bg-sky-soft text-sky" label="Thời gian câu" value={duration(s.activeSecs * 1000)} sub={`${s.sessions} lượt tự động`} />
            <MetricCard icon={<span className="text-[13px]">✦</span>} accent="bg-purple-soft text-purple" label="Số loài" value={num(s.species)} unit="loài" sub={`${view.newSpecies} loài mới trong kỳ`} />
          </div>

          {view.byDay.length > 1 && (
            <Card>
              <CardTitle right={<Checkbox checked={splitQuality} onChange={setSplitQuality} label="Chia theo phẩm chất" />}>Xu hướng theo ngày</CardTitle>
              <div className="mb-2 flex gap-4 text-[12px]">
                {splitQuality ? <>
                  <span className="text-normal">■ Thường</span><span className="text-purple">■ Tím</span><span className="text-gold">■ Vàng</span>
                </> : <span className="text-normal">■ Số cá</span>}
                <span className="text-gold">— Tiền trung bình (trục phải)</span>
              </div>
              <DayBars today={today.dayKey}
                days={splitQuality ? view.byDay : view.byDay.map((d) => ({ ...d, normal: d.catches, gold: 0, purple: 0 }))} />
            </Card>
          )}

          <div className="grid grid-cols-2 gap-5">
            <Card>
              <CardTitle>Phẩm chất</CardTitle>
              <div className="flex items-center gap-6">
                <Donut gold={s.gold} purple={s.purple} normal={s.normal} />
                <table className="flex-1 border-separate border-spacing-0">
                  <tbody>{[qRow("gold", s.gold, "Vàng"), qRow("purple", s.purple, "Tím"), qRow("normal", s.normal, "Thường")]}</tbody>
                </table>
              </div>
            </Card>
            {preset === "current" ? (
              <Card>
                <CardTitle right={<span>{s.catches} con trong lượt</span>}>Vừa câu được</CardTitle>
                <CatchRows catches={view.catches.slice(0, 6)} newestId={lastCatch?.id} />
              </Card>
            ) : (
              <Card>
                <CardTitle>Chu kỳ 24 giờ</CardTitle>
                <HourBars data={view.byHour} soft height={140} />
                <p className="mt-2 text-[13px] text-ink2">Bạn câu nhiều nhất vào <b className="text-ink">{cycleLabel(peak)}:00 – {cycleLabel(peak)}:59</b></p>
              </Card>
            )}
          </div>

          <Card>
            <CardTitle>Tiền: bán sống so với nấu súp</CardTitle>
            <div className="grid grid-cols-2 gap-4">
              {[{ title: "Bán sống", a: view.value.raw, active: !soup },
                ...(soup ? [{ title: modeText(modeString(mode), true), a: view.value.value, active: true }] : [])].map((x) => (
                <div key={x.title} className={cx("rounded-card border p-4", x.active && soup && x.title !== "Bán sống" ? "border-brand bg-brand-soft" : "border-line")}>
                  <div className="flex justify-between">
                    <span className={cx("text-[13px]", x.title !== "Bán sống" ? "font-semibold text-brand" : "text-ink2")}>{x.title}</span>
                    {x.title !== "Bán sống" && view.value.value.avg !== view.value.raw.avg && (
                      <span className="rounded-full bg-success px-2 text-[12px] font-semibold text-white">
                        {view.value.value.avg >= view.value.raw.avg ? "+" : "−"}{xu(Math.abs(view.value.value.avg - view.value.raw.avg))}
                      </span>
                    )}
                  </div>
                  <p className="mt-1 text-[28px] font-bold tabular">{xu(x.a.avg)}</p>
                  <p className="text-[12px] text-ink2">Thấp nhất {num(x.a.min)} · Cao nhất {num(x.a.max)}</p>
                </div>
              ))}
              {!soup && <div className="flex items-center rounded-card border border-dashed border-line p-4 text-[13px] text-ink2">Chọn “Súp” ở thanh lọc để so với giá nấu Súp Cá Theo Mùa.</div>}
            </div>
            {soup && <p className="mt-3 text-[13px]">{num(view.value.pots)} nồi súp ({num(view.value.pots * 2)} con) · {num(view.value.soldRaw)} con bán sống (loài không nấu được, con lẻ{mode.normalOnly ? ", cá tím và vàng" : ""})</p>}
            <p className="mt-2 text-[12px] text-muted">Thấp nhất: mọi con 1 sao. Cao nhất: mọi con 3 sao. Trung bình: giả định 65% con 1 sao, 30% con 2 sao, 5% con 3 sao. Mỗi nồi súp nấu từ 2 con, giá nồi bằng tổng giá 2 con nhân hệ số.</p>
          </Card>

          <Card>
            <CardTitle right={
              <div className="flex h-[30px] w-[240px] items-center gap-2 rounded-btn border border-line px-2.5">
                <IconSearch size={14} className="text-muted" />
                <input value={search} onChange={(e) => setSearch(e.target.value)} placeholder="Tìm loài…" className="flex-1 bg-transparent text-[13px] text-ink outline-none" />
              </div>}>Bảng xếp hạng loài</CardTitle>
            <table className="w-full border-separate border-spacing-0">
              <thead><tr><Th>#</Th><Th>Loài</Th><Th>Phẩm chất</Th><Th>Số con</Th><Th right>% tổng</Th><Th right>Tiền bán sống (TB)</Th><Th right>Nấu súp được</Th></tr></thead>
              <tbody>
                {species.map((x) => (
                  <tr key={x.itemId} className="hover:bg-surface2/50">
                    <Td className="w-8 text-muted">{view.species.indexOf(x) + 1}</Td>
                    <Td><FishCell itemId={x.itemId} quality={x.quality} name={x.name} /></Td>
                    <Td><QualityText quality={x.quality} /></Td>
                    <Td><div className="flex items-center gap-3"><span className="w-8">{x.catches}</span>
                      <div className="h-1.5 w-[160px] rounded-full bg-surface2"><div className="h-full rounded-full bg-brand/60" style={{ width: `${(x.catches / maxSpecies) * 100}%` }} /></div></div></Td>
                    <Td right>{num1((x.catches / total) * 100)}%</Td>
                    <Td right>{xu(x.value.avg)}</Td>
                    <Td right className={x.fishSoup ? "text-success" : "text-muted"}>{x.fishSoup ? "✓" : "—"}</Td>
                  </tr>
                ))}
              </tbody>
            </table>
          </Card>

          {active == null && inRange.length > 0 && (
            <Card>
              <CardTitle right={<span>{inRange.length} lượt · nghỉ hơn 5 phút thì sang lượt mới</span>}>Các lượt tự động</CardTitle>
              <table className="w-full border-separate border-spacing-0">
                <thead><tr><Th>Lượt</Th><Th>Ngày</Th><Th>Giờ</Th><Th right>Thời gian câu</Th><Th right>Số cá</Th><Th right>Tiền bán sống (thấp nhất)</Th><Th right /></tr></thead>
                <tbody>
                  {inRange.slice(0, 50).map((a) => (
                    <tr key={a.id} className="group hover:bg-surface2/50">
                      <Td className="text-ink2">#{a.id}</Td>
                      <Td>{dayKeyText(a.dayKey)}</Td>
                      <Td>{clock(a.startedAt)} – {clock(a.endedAt)}</Td>
                      <Td right>{duration(a.activeSecs * 1000)}</Td>
                      <Td right>{num(a.catches)}</Td>
                      <Td right>{xu(a.minValue)}</Td>
                      <Td right className="py-1">
                        <span className="inline-flex items-center gap-1">
                          <button className="px-1 font-semibold text-brand hover:underline" onClick={() => setSessionId(a.id)}>Xem</button>
                          <DeleteButton title="Xóa lượt này và cá trong lượt" onClick={() => askDeleteAuto(a)} />
                        </span>
                      </Td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </Card>
          )}

          <Card>
            <CardTitle right={view.catches.length < s.catches && <span>{view.catches.length} con gần nhất</span>}>Từng con</CardTitle>
            <CatchTable catches={view.catches} withDay showManual onDelete={askDeleteCatch} />
          </Card>
        </>
      )}
    </div>
  );
}
