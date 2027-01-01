import { useApp } from "../../stores/app";
import type { Manual, TodayView } from "../../services/types";
import { duration, modeText, num, num1, range, weekday, dayKeyText, xu, clock } from "../../lib/format";
import { Button, Card, CardTitle, Empty, Pill, QualityBar, cx } from "../../components/ui/kit";
import { CatchRows, FishAvatar, MetricCard, SpeciesTiles } from "../../components/ui/fishing";
import { HourBars, cycleIndex, cycleLabel } from "../../components/charts/charts";
import { IconClock, IconFish, IconFlag, IconInfo, IconStop, IconTrend } from "../../components/ui/icons";
import { statusInfo } from "../../components/shell/Shell";

function greeting(h: number) {
  if (h >= 22 || h < 6) return "Khuya rồi, câu nốt vài con nhé!";
  if (h < 11) return "Chào buổi sáng, đi câu thôi!";
  if (h < 14) return "Buổi trưa câu cá thư thả nhé!";
  if (h < 18) return "Chiều nay câu được gì rồi?";
  return "Buổi tối câu cá thư giãn nhé!";
}

function GameBanner() {
  const status = useApp((s) => s.status);
  if (!status || status.state === "watching" || status.state === "starting") return null;
  const info = statusInfo(status);
  const text = {
    no_game: "Mở Petit Planet, app sẽ tự đếm mỗi khi có toast cá. Nên để game ở chế độ Toàn màn hình để đọc được UID.",
    minimized: "Game đang thu nhỏ nên không có hình để đọc. Mở lại cửa sổ game là app đếm tiếp.",
    error: status.message ?? "Không đọc được màn hình game. App sẽ tự thử lại sau vài giây.",
  }[status.state as "no_game" | "minimized" | "error"];
  return (
    <div className={cx("flex items-center gap-2.5 rounded-[14px] px-4 py-2.5 text-[13px] ring-1 ring-line/60",
      info.tone === "danger" ? "bg-danger-soft text-danger" : info.tone === "warning" ? "bg-warning-soft text-warning" : "bg-surface2 text-ink2")}>
      <IconInfo size={16} className="shrink-0" />
      <span>{text}</span>
    </div>
  );
}

function OpenManual({ m }: { m: Manual }) {
  const { openDialog, setTab } = useApp();
  const s = m.summary;
  return (
    <Card accent className="flex flex-col">
      <div className="flex items-center gap-2">
        <span className="size-2.5 rounded-full bg-success" />
        <h2 className="text-[18px] font-semibold">{m.label}</h2>
        <span className="flex-1" />
        <Pill tone="success">Đang mở</Pill>
      </div>
      <p className="mt-1 text-[13px] text-ink2">
        Bắt đầu {clock(m.startedAt)} · đã chạy {duration(m.durationMs)} · tự kết thúc lúc 06:00
      </p>
      <div className="mt-4 grid grid-cols-3 gap-4">
        <div><p className="text-[32px] font-bold leading-none tabular">{num(s.catches)}</p><p className="mt-1 text-[13px] text-ink2">con cá</p></div>
        <div>
          <p className="text-[32px] font-bold leading-none tabular">{num(m.value.value.avg)}<span className="ml-1 text-[16px] font-medium">Xu</span></p>
          <p className="mt-1 text-[13px] text-ink2">tiền (trung bình) · {range(m.value.value.min, m.value.value.max)}</p>
        </div>
        <div>
          <p className="text-[32px] font-bold leading-none tabular">{m.fishPerWallHour != null ? num1(m.fishPerWallHour) : "–"}</p>
          <p className="mt-1 text-[13px] text-ink2">con/giờ (giờ đồng hồ)</p>
        </div>
      </div>
      <div className="mt-4 flex items-center gap-3">
        <QualityBar gold={s.gold} purple={s.purple} normal={s.normal} className="flex-1" />
        <span className="text-[13px] text-ink2">{s.gold} vàng · {s.purple} tím · {s.normal} thường</span>
      </div>
      {m.recent.length > 0 && (
        <div className="mt-4 flex flex-wrap items-center gap-2 text-[13px]">
          <span className="text-muted">Vừa câu</span>
          {m.recent.map((c) => (
            <span key={c.id} className="flex items-center gap-1.5 rounded-full bg-surface2 py-0.5 pl-0.5 pr-2.5">
              <FishAvatar itemId={c.itemId} quality={c.quality} size={22} />
              <span className="font-medium">{c.name}</span>
              <span className="text-muted tabular">{clock(c.at)}</span>
            </span>
          ))}
        </div>
      )}
      <div className="mt-4 flex justify-between border-t border-line pt-4">
        <Button onClick={() => setTab("sessions", m.id)}>Xem chi tiết</Button>
        <Button variant="danger-outline" onClick={() => openDialog("close-session")}><IconStop size={12} /> Kết thúc lượt câu</Button>
      </div>
    </Card>
  );
}

function NoManual({ last, today }: { last: Manual | null; today: TodayView }) {
  const { openDialog, setTab } = useApp();
  const autoClosed = last && last.state === "day_end" && last.endedAt === today.dayStart;
  return (
    <Card className="flex flex-col gap-3">
      {autoClosed && (
        <div className="rounded-card border border-warning/40 bg-warning-soft p-4">
          <p className="text-[14px]"><b>Lượt câu ‘{last.label}’ đã tự kết thúc lúc 06:00</b> vì hết ngày chơi · {last.summary.catches} con · {xu(last.value.value.avg)}</p>
          <div className="mt-3 flex gap-2">
            <Button variant="primary" size="md" onClick={() => setTab("sessions", last.id)}>Xem kết quả</Button>
            <Button size="md" onClick={() => openDialog("open-session")}>Mở lượt câu mới</Button>
          </div>
        </div>
      )}
      {!autoClosed && (
        <>
          <div className="flex items-start gap-3">
            <span className="flex size-9 shrink-0 items-center justify-center rounded-[10px] bg-brand-soft text-brand"><IconFlag size={17} /></span>
            <div>
              <h2 className="text-[15px] font-semibold">Chưa có lượt câu nào đang mở</h2>
              <p className="text-[13px] text-ink2">
            Câu cho khách hay muốn đếm riêng một buổi? Mở lượt câu để đếm số cá và tiền từ lúc này.
            Lượt câu chạy đến khi bạn kết thúc, hoặc tự kết thúc lúc 06:00.
              </p>
            </div>
          </div>
          <div className="flex gap-2 pl-12">
            <Button variant="primary" size="md" onClick={() => openDialog("open-session")}><IconFlag size={14} /> Mở lượt câu mới</Button>
            {last && <Button size="md" onClick={() => setTab("sessions", last.id)}>Lượt câu gần nhất: {last.label}</Button>}
          </div>
        </>
      )}
    </Card>
  );
}

const Q_WORD: Record<string, string> = { gold: "Vàng", purple: "Tím", normal: "Thường" };

/** Sea band at the top of Hôm nay: greeting, today's totals and the latest catch, which pops in when it lands. */
function Hero({ today }: { today: TodayView }) {
  const lastCatch = useApp((s) => s.lastCatch);
  const s = today.summary;
  const now = new Date(today.now);
  const latest = today.recent[0];
  const fresh = !!latest && lastCatch?.id === latest.id;
  return (
    <section className="sea relative overflow-hidden rounded-[24px] px-7 pb-10 pt-6 text-white shadow-[0_14px_30px_-14px_rgba(20,90,110,.55)]">
      <svg className="pointer-events-none absolute inset-x-0 bottom-0 h-16 w-[calc(100%+120px)]" viewBox="0 0 1200 64" preserveAspectRatio="none" aria-hidden>
        <path className="wave-slow" fill="rgba(255,255,255,.10)" d="M0 30 Q 75 10 150 30 T 300 30 T 450 30 T 600 30 T 750 30 T 900 30 T 1050 30 T 1200 30 V64 H0Z" />
        <path className="wave" fill="rgba(255,255,255,.16)" d="M0 42 Q 60 26 120 42 T 240 42 T 360 42 T 480 42 T 600 42 T 720 42 T 840 42 T 960 42 T 1080 42 T 1200 42 V64 H0Z" />
      </svg>
      <span className="pointer-events-none absolute -right-10 -top-16 size-56 rounded-full bg-white/10" aria-hidden />
      <span className="pointer-events-none absolute right-48 top-6 size-3 rounded-full bg-white/25" aria-hidden />
      <span className="pointer-events-none absolute right-56 top-14 size-1.5 rounded-full bg-white/30" aria-hidden />

      <div className="relative flex items-center gap-6">
        <div className="min-w-0 flex-1">
          <p className="text-[13px] font-medium text-white/75">
            Ngày chơi {weekday(today.dayKey)} {dayKeyText(today.dayKey)} · còn {duration(today.dayEnd - today.now)} đến 06:00
          </p>
          <h2 className="mt-1 text-[26px] font-extrabold leading-tight tracking-tight">{greeting(now.getHours())}</h2>
          <div className="mt-4 flex flex-wrap gap-2">
            {s.species > 0
              ? <span className="flex items-baseline gap-1.5 rounded-full bg-white/15 px-3.5 py-1.5 ring-1 ring-white/20">
                  <b className="text-[17px] font-extrabold tabular">{s.species}</b><span className="text-[13px] text-white/80">loài đã câu</span>
                </span>
              : <span className="rounded-full bg-white/15 px-3.5 py-1.5 text-[13px] text-white/85 ring-1 ring-white/20">Ngày mới, chưa có con nào</span>}
            {today.manual && (
              <span className="flex items-center gap-1.5 rounded-full bg-white/15 px-3.5 py-1.5 text-[13px] ring-1 ring-white/20">
                <span className="size-2 animate-pulse rounded-full bg-[#7dffb0]" />Lượt câu “{today.manual.label}” đang mở
              </span>
            )}
            {s.gold > 0 && <span className="flex items-center gap-1.5 rounded-full bg-[#ffd36b]/25 px-3.5 py-1.5 text-[13px] font-semibold ring-1 ring-[#ffd36b]/50">★ {s.gold} cá vàng</span>}
          </div>
        </div>

        <div key={latest?.id ?? "none"} className={cx("relative flex w-[300px] shrink-0 items-center gap-4 rounded-[20px] bg-white/95 p-3.5 pr-5 text-ink shadow-[0_10px_24px_-12px_rgba(0,0,0,.45)]", fresh && "pop")}>
          {latest ? (
            <>
              <span className="bob"><FishAvatar itemId={latest.itemId} quality={latest.quality} size={62} /></span>
              <div className="min-w-0 flex-1">
                <p className="text-[11px] font-bold uppercase tracking-wider text-brand">Vừa câu được · {clock(latest.at)}</p>
                <p className="truncate text-[17px] font-extrabold leading-6" title={latest.name}>{latest.name}</p>
                <p className="text-[12px] text-ink2">
                  <span className={latest.quality === "gold" ? "font-semibold text-gold" : latest.quality === "purple" ? "font-semibold text-purple" : ""}>{Q_WORD[latest.quality]}</span>
                  {" · "}<span className="tabular">{range(latest.priceMin, latest.priceMax)} Xu</span>
                </p>
              </div>
              {fresh && <span className="plus-one pointer-events-none absolute -top-2 right-4 rounded-full bg-coral px-2 py-0.5 text-[12px] font-extrabold text-white shadow">+1</span>}
            </>
          ) : (
            <>
              <span className="bob flex size-[62px] items-center justify-center rounded-[14px] bg-brand-soft text-brand"><IconFish size={30} /></span>
              <div>
                <p className="text-[15px] font-bold">Đang chờ con đầu tiên</p>
                <p className="text-[12px] text-ink2">Câu được cá là nó hiện ở đây.</p>
              </div>
            </>
          )}
        </div>
      </div>
    </section>
  );
}

export default function TodayPage() {
  const { today, lastCatch, setTab } = useApp();
  if (!today) return <Empty title="Đang tải…" />;
  const s = today.summary;
  const now = new Date(today.now);
  const diff = s.catches - today.yesterdayCatches;
  const nowIdx = cycleIndex(now.getHours());
  const peak = today.byHour.indexOf(Math.max(...today.byHour));
  return (
    <div className="flex flex-col gap-5">
      <GameBanner />
      <Hero today={today} />

      <div className="grid grid-cols-4 gap-4">
        <MetricCard icon={<IconFish size={16} />} label="Số cá hôm nay" value={num(s.catches)} unit="con"
          right={today.yesterdayCatches > 0 || s.catches > 0
            ? <span className={cx("text-[12px] font-semibold", diff >= 0 ? "text-success" : "text-danger")} title="So với hôm qua">{diff >= 0 ? "▲" : "▼"} {Math.abs(diff)}</span>
            : null}
          sub={`${s.gold} vàng · ${s.purple} tím · ${s.normal} thường`} />
        <MetricCard icon={<span className="text-[11px] font-extrabold">Xu</span>} accent="bg-gold-soft text-gold"
          label={<span title="Tiền hôm nay, trung bình theo tỷ lệ sao giả định 65/30/5">Tiền</span>}
          right={<span className="rounded-full bg-surface2 px-2 py-0.5 text-[12px]">{modeText(today.value.mode)}</span>}
          value={num(today.value.value.avg)} unit="Xu"
          sub={`Thấp nhất ${num(today.value.value.min)} · Cao nhất ${num(today.value.value.max)}`} />
        <MetricCard icon={<IconTrend size={16} />} accent="bg-coral-soft text-coral" label="Cá mỗi giờ"
          value={s.fishPerHour != null ? num1(s.fishPerHour) : "–"} unit="con/giờ" sub="Tính lúc đang câu" />
        <MetricCard icon={<IconClock size={16} />} accent="bg-sky-soft text-sky" label="Thời gian câu" value={duration(s.activeSecs * 1000)}
          sub={`${s.sessions} lượt tự động hôm nay`} />
      </div>

      <div className="grid grid-cols-[minmax(0,1.35fr)_minmax(0,1fr)] gap-5">
        <div className="flex min-w-0 flex-col gap-5">
          {today.manual ? <OpenManual m={today.manual} /> : <NoManual last={today.lastManual} today={today} />}
          <Card>
            <CardTitle right={s.catches > 0 && <>
              <span>Giờ câu nhiều nhất: <b className="text-ink">{cycleLabel(peak)}:00</b></span>
              <span className="flex items-center gap-1 text-now"><span className="size-2.5 rounded-[2px] border-[1.5px] border-now" />Bây giờ {String(now.getHours()).padStart(2, "0")}:00</span>
            </>}>Theo giờ hôm nay</CardTitle>
            <HourBars data={today.byHour} now={nowIdx} height={130} />
          </Card>
        </div>
        <Card className="min-w-0">
          <CardTitle right={<>
            <span>Hôm nay · {s.catches} con</span>
            <button className="font-semibold text-brand hover:underline" onClick={() => setTab("stats")}>Xem tất cả</button>
          </>}>Vừa câu được</CardTitle>
          {today.recent.length
            ? <CatchRows catches={today.recent} newestId={lastCatch?.id} />
            : <Empty title="Chưa có con nào hôm nay">Câu được cá là con đó hiện ở đây sau khoảng nửa giây.</Empty>}
        </Card>
      </div>

      {today.topSpecies.length > 0 && (
        <Card>
          <CardTitle>Loài câu nhiều nhất hôm nay</CardTitle>
          <SpeciesTiles species={today.topSpecies} more={today.speciesTotal - today.topSpecies.length} />
        </Card>
      )}
    </div>
  );
}
