import { useEffect, useMemo, useState } from "react";
import { api } from "../../services/ipc";
import { useApp } from "../../stores/app";
import type { Manual, ManualDetail } from "../../services/types";
import { clock, dayDate, dayKeyText, dayMonth, duration, modeText, num, num1, range, weekday, xu } from "../../lib/format";
import { Button, Card, CardTitle, Empty, Pill, cx } from "../../components/ui/kit";
import { CatchTable, MetricCard, SpeciesTable } from "../../components/ui/fishing";
import { IconCopy, IconFlag, IconSearch, IconStop, IconTrash } from "../../components/ui/icons";
import { askDeleteCatch, askDeleteManual } from "../records";

function statePill(m: Manual) {
  if (m.state === "open") return <Pill tone="success">Đang mở</Pill>;
  if (m.state === "day_end") return <Pill tone="warning">Tự kết thúc 06:00</Pill>;
  return <Pill tone="muted">Đã kết thúc</Pill>;
}

function groupLabel(dayKey: string, todayKey?: string) {
  if (dayKey === todayKey) return "Hôm nay";
  if (todayKey) {
    const t = dayDate(todayKey);
    t.setDate(t.getDate() - 1);
    const key = `${t.getFullYear()}-${String(t.getMonth() + 1).padStart(2, "0")}-${String(t.getDate()).padStart(2, "0")}`;
    if (key === dayKey) return "Hôm qua";
  }
  return dayKeyText(dayKey);
}

function Detail({ id, onDeleted }: { id: number; onDeleted: () => void }) {
  const { revision, openDialog, toast } = useApp();
  const [d, setD] = useState<ManualDetail | null | undefined>(undefined);
  useEffect(() => { api.manualDetail(id).then(setD).catch(console.error); }, [id, revision]);
  if (d === undefined) return <Empty title="Đang tải…" />;
  if (d === null) return <Empty title="Lượt câu này không còn" />;
  const m = d.session;
  const s = m.summary;
  const soup = m.value.mode !== "raw";
  const copy = () => navigator.clipboard.writeText(d.shareText).then(() => toast("Đã sao chép kết quả"));
  const end = m.endedAt ?? m.endsBy;
  return (
    <div className="flex flex-col gap-4">
      <Card>
        <div className="flex items-start gap-3">
          <div className="min-w-0 flex-1">
            <h2 className="truncate text-[28px] font-bold">{m.label}</h2>
            <p className="mt-1 text-[13px] text-ink2">
              Ngày chơi {weekday(m.dayKey)} {dayKeyText(m.dayKey)} · {clock(m.startedAt)} → {m.state === "open" ? "đang mở" : clock(end)} · {duration(m.durationMs)}
              {m.state === "user" && " · Bạn kết thúc"}{m.state === "day_end" && " · Tự kết thúc vì hết ngày chơi"}
              {m.state !== "open" && s.activeSecs > 0 && ` · ${duration(s.activeSecs * 1000)} câu`}
            </p>
          </div>
          {m.state === "open" && <Button variant="danger-outline" onClick={() => openDialog("close-session")}><IconStop size={12} /> Kết thúc lượt câu</Button>}
          <Button onClick={copy}><IconCopy size={14} /> Sao chép kết quả</Button>
          <Button variant="ghost" title="Xóa lượt câu" aria-label="Xóa lượt câu" onClick={() => askDeleteManual(m, onDeleted)}><IconTrash size={15} /></Button>
        </div>
      </Card>
      <div className="grid grid-cols-4 gap-3">
        <MetricCard label="Số cá" value={num(s.catches)} unit="con" sub={`${s.gold} vàng · ${s.purple} tím · ${s.normal} thường`} />
        <MetricCard label="Tiền (trung bình)" value={num(m.value.value.avg)} unit="Xu" sub={range(m.value.value.min, m.value.value.max)} />
        <MetricCard label="Cá mỗi giờ" value={m.fishPerWallHour != null ? num1(m.fishPerWallHour) : "–"} unit="con/giờ" sub="tính từ lúc mở" />
        <MetricCard label="Số loài" value={num(s.species)} unit="loài" sub="trong lượt câu" />
      </div>
      <Card>
        <CardTitle right={<button className="font-semibold text-brand hover:underline" onClick={() => openDialog("price-mode")}>Đổi cách tính</button>}>Tiền của lượt câu</CardTitle>
        <div className="flex items-baseline justify-between border-b border-line py-2">
          <span className="text-ink2">Bán sống</span>
          <span><b className="text-[18px] tabular">{xu(m.value.raw.avg)}</b> <span className="text-[12px] text-muted">{range(m.value.raw.min, m.value.raw.max)}</span></span>
        </div>
        {soup && (
          <>
            <div className="flex items-baseline justify-between py-2">
              <span className="font-semibold text-brand">{modeText(m.value.mode, true)}</span>
              <span><b className="text-[18px] tabular">{xu(m.value.value.avg)}</b> <span className="text-[12px] text-muted">{range(m.value.value.min, m.value.value.max)}</span></span>
            </div>
            <p className="text-[13px] text-ink2">
              {m.value.pots} nồi · {m.value.soldRaw} con bán sống
              {m.value.value.avg - m.value.raw.avg !== 0 && <> · <b className={m.value.value.avg >= m.value.raw.avg ? "text-success" : "text-danger"}>
                {m.value.value.avg >= m.value.raw.avg ? "lời thêm" : "ít hơn"} {xu(Math.abs(m.value.value.avg - m.value.raw.avg))}</b></>}
            </p>
          </>
        )}
      </Card>
      {d.stats.species.length > 0 && <Card><CardTitle>Loài trong lượt câu</CardTitle><SpeciesTable species={d.stats.species} /></Card>}
      <Card>
        <CardTitle>Từng con trong lượt câu</CardTitle>
        {d.stats.catches.length ? <CatchTable catches={d.stats.catches} onDelete={askDeleteCatch} /> : <Empty title="Chưa có con nào trong lượt câu" />}
      </Card>
      <Card accent>
        <CardTitle right={<Button variant="primary" size="md" onClick={copy}>Sao chép</Button>}>Kết quả để gửi khách</CardTitle>
        <pre className="selectable whitespace-pre-wrap rounded-btn bg-surface2 p-4 font-mono text-[13px] leading-relaxed">{d.shareText}</pre>
      </Card>
    </div>
  );
}

export default function SessionsPage() {
  const { revision, focusManual, today, openDialog } = useApp();
  const [list, setList] = useState<Manual[] | null>(null);
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState<number | null>(focusManual);
  useEffect(() => { api.manualList(200).then(setList).catch(console.error); }, [revision]);
  useEffect(() => { if (focusManual) setSelected(focusManual); }, [focusManual]);
  // Pick the newest lượt câu when none is chosen or the chosen one was deleted.
  useEffect(() => {
    if (list && (selected == null || !list.some((m) => m.id === selected))) setSelected(list[0]?.id ?? null);
  }, [list, selected]);
  const groups = useMemo(() => {
    const out: { label: string; items: Manual[] }[] = [];
    for (const m of (list ?? []).filter((m) => m.label.toLowerCase().includes(query.toLowerCase()))) {
      const label = groupLabel(m.dayKey, today?.dayKey);
      if (out.at(-1)?.label !== label) out.push({ label, items: [] });
      out.at(-1)!.items.push(m);
    }
    return out;
  }, [list, query, today?.dayKey]);
  return (
    <div className="grid grid-cols-[minmax(280px,0.8fr)_minmax(0,1.5fr)] gap-5">
      <div className="flex flex-col gap-3">
        <Button variant="primary" size="xl" disabled={!!today?.manual} onClick={() => openDialog("open-session")}
          title={today?.manual ? "Đang có lượt câu mở. Kết thúc lượt đó trước." : undefined}>
          <IconFlag size={14} /> Mở lượt câu mới
        </Button>
        <p className="text-[12px] text-muted">Lượt câu do bạn tự mở và kết thúc, để đếm riêng cá và tiền cho một buổi hay một khách. Các lượt app tự chia nằm ở tab Thống kê.</p>
        <div className="flex h-[34px] items-center gap-2 rounded-btn border border-line bg-surface px-3">
          <IconSearch size={15} className="text-muted" />
          <input value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Tìm theo tên lượt câu…"
            className="flex-1 bg-transparent text-[13px] outline-none" />
        </div>
        {list && !list.length && <Empty title="Chưa có lượt câu nào">Mở lượt câu khi câu cho khách để đếm riêng số cá và tiền.</Empty>}
        {groups.map((g) => (
          <div key={g.label} className="flex flex-col gap-2">
            <p className="mt-1 text-[12px] font-semibold text-ink2">{g.label}</p>
            {g.items.map((m) => (
              <button key={m.id} onClick={() => setSelected(m.id)}
                className={cx("rounded-card border bg-surface p-3 text-left transition", m.id === selected ? "border-brand border-[1.5px]" : "border-line hover:border-ink2/40")}>
                <div className="flex items-center justify-between gap-2"><b className="truncate text-[14px]">{m.label}</b>{statePill(m)}</div>
                <p className="text-[13px] text-ink2">{dayMonth(m.startedAt)} · {clock(m.startedAt)} – {m.state === "open" ? "nay" : clock(m.endedAt ?? m.endsBy)} · {duration(m.durationMs)}</p>
                <p className="text-[13px]">{m.summary.catches} con · {xu(m.value.value.avg)}</p>
              </button>
            ))}
          </div>
        ))}
      </div>
      <div className="min-w-0">
        {selected != null ? <Detail id={selected} onDeleted={() => setSelected(null)} /> : <Empty title="Chọn một lượt câu để xem" />}
      </div>
    </div>
  );
}
