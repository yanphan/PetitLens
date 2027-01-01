// Open session, close session and price-mode dialogs.
import { useEffect, useState } from "react";
import { api } from "../../services/ipc";
import { useApp } from "../../stores/app";
import { duration, modeString, num, parseMode, range, xu, type ModeParts } from "../../lib/format";
import { Button, Checkbox, Dialog, cx } from "../../components/ui/kit";
import { IconFlag, IconStop } from "../../components/ui/icons";

function OpenSession() {
  const { openDialog, bump, toast } = useApp();
  const [label, setLabel] = useState("");
  const [busy, setBusy] = useState(false);
  const close = () => openDialog(null);
  const submit = async () => {
    setBusy(true);
    try {
      const m = await api.manualStart(label.trim() || null);
      bump();
      toast(`Đã mở lượt câu ${m.label}`);
      close();
    } catch (e) {
      toast(`Không mở được lượt câu: ${e}`);
    } finally {
      setBusy(false);
    }
  };
  return (
    <Dialog title="Mở lượt câu mới" onClose={close}
      footer={<><Button onClick={close}>Huỷ</Button><Button variant="primary" disabled={busy} onClick={submit}><IconFlag size={14} /> Bắt đầu</Button></>}>
      <label className="text-[13px] font-medium">Tên lượt câu</label>
      <input autoFocus value={label} onChange={(e) => setLabel(e.target.value)} onKeyDown={(e) => e.key === "Enter" && submit()}
        placeholder="Ví dụ: Khách A" maxLength={60}
        className="mt-1.5 h-[38px] w-full rounded-btn border border-line bg-surface px-3 text-[14px] outline-none focus:border-brand focus:ring-2 focus:ring-brand-soft" />
      <p className="mt-3 text-[13px] text-ink2">
        Lượt câu đếm mọi con cá từ bây giờ đến khi bạn kết thúc. Nếu quên, lượt câu tự kết thúc lúc 06:00 khi hết ngày chơi.
        Để trống tên thì app đặt theo giờ mở.
      </p>
    </Dialog>
  );
}

function CloseSession() {
  const { openDialog, today, bump, toast, setTab } = useApp();
  const m = today?.manual;
  const [busy, setBusy] = useState(false);
  const close = () => openDialog(null);
  const submit = async () => {
    setBusy(true);
    try {
      const done = await api.manualStop();
      bump();
      close();
      if (done) {
        const detail = await api.manualDetail(done.id);
        toast(`Đã kết thúc lượt câu ${done.label} · ${done.summary.catches} con`, detail
          ? { label: "Sao chép kết quả", run: () => void navigator.clipboard.writeText(detail.shareText) }
          : undefined);
        setTab("sessions", done.id);
      }
    } catch (e) {
      toast(`Không kết thúc được lượt câu: ${e}`);
    } finally {
      setBusy(false);
    }
  };
  return (
    <Dialog title="Kết thúc lượt câu?" onClose={close}
      footer={<><Button onClick={close}>Tiếp tục câu</Button><Button variant="danger" disabled={busy || !m} onClick={submit}><IconStop size={12} /> Kết thúc</Button></>}>
      {m ? (
        <div className="text-[14px]">
          <p><b>{m.label}</b> · đã chạy {duration(m.durationMs)}</p>
          <p className="mt-2 text-[24px] font-bold tabular">{num(m.summary.catches)} con · {xu(m.value.value.avg)}</p>
          <p className="text-[13px] text-ink2">{range(m.value.value.min, m.value.value.max)} Xu · {m.summary.gold} vàng · {m.summary.purple} tím · {m.summary.normal} thường</p>
          <p className="mt-3 text-[13px] text-ink2">Cá câu sau khi kết thúc vẫn được đếm vào thống kê ngày, chỉ không tính vào lượt câu này.</p>
        </div>
      ) : <p className="text-[14px] text-ink2">Không có lượt câu nào đang mở.</p>}
    </Dialog>
  );
}

const LEVELS: { level: ModeParts["level"]; label: string }[] = [
  { level: "1.1", label: "×1,1" }, { level: "1.15", label: "×1,15" }, { level: "1.2", label: "×1,2" },
];

export function PriceModePicker({ value, onChange }: { value: ModeParts; onChange: (p: ModeParts) => void }) {
  const opt = (active: boolean, title: string, sub: string, onClick: () => void) => (
    <button onClick={onClick} className={cx("w-full rounded-card border p-3 text-left transition",
      active ? "border-brand bg-brand-soft" : "border-line hover:bg-surface2")}>
      <p className={cx("text-[14px] font-semibold", active && "text-brand")}>{title}</p>
      <p className="text-[12px] text-ink2">{sub}</p>
    </button>
  );
  return (
    <div className="flex flex-col gap-2">
      {opt(!value.soup, "Bán sống", "Mỗi con bán theo giá cá.", () => onChange({ ...value, soup: false }))}
      <div className={cx("rounded-card border p-3 transition",
        value.soup ? "border-brand bg-brand-soft" : "border-line hover:bg-surface2")}>
        <button className="w-full text-left" onClick={() => onChange({ ...value, soup: true })}>
          <p className={cx("text-[14px] font-semibold", value.soup && "text-brand")}>Nấu Súp Cá Theo Mùa</p>
          <p className="text-[12px] text-ink2">
            Mỗi nồi dùng 2 con, bán được tổng giá 2 con nhân hệ số theo cấp nấu. Con lẻ và loài không nấu được tính bán sống.
          </p>
        </button>
        <div className="mt-2.5 flex items-center gap-2">
          <span className="text-[12px] text-muted">Cấp nấu</span>
          {LEVELS.map((l) => (
            <button key={l.level} onClick={() => onChange({ ...value, soup: true, level: l.level })}
              className={cx("rounded-full border px-3 py-1 text-[12px] font-semibold transition",
                value.soup && value.level === l.level
                  ? "border-brand bg-brand text-on-brand"
                  : "border-line text-ink2 hover:bg-surface2")}>
              {l.label}
            </button>
          ))}
        </div>
        <div className={cx("pt-2.5", !value.soup && "pointer-events-none opacity-45")}>
          <Checkbox checked={value.normalOnly} onChange={(normalOnly) => onChange({ ...value, normalOnly })}
            label="Chỉ nấu cá thường (giữ cá tím, cá vàng để bán sống)" />
        </div>
      </div>
    </div>
  );
}

function PriceMode() {
  const { openDialog, bump, toast } = useApp();
  const [value, setValue] = useState<ModeParts | null>(null);
  useEffect(() => { api.priceMode().then((m) => setValue(parseMode(m))).catch(console.error); }, []);
  const close = () => openDialog(null);
  const save = async () => {
    if (!value) return;
    await api.setPriceMode(modeString(value));
    bump();
    toast("Đã đổi cách tính tiền");
    close();
  };
  return (
    <Dialog title="Cách tính tiền" onClose={close} width={500}
      footer={<><Button onClick={close}>Huỷ</Button><Button variant="primary" onClick={save}>Lưu</Button></>}>
      {value && <PriceModePicker value={value} onChange={setValue} />}
      <p className="mt-3 text-[12px] text-muted">
        App không đọc được số sao của cá, nên mỗi số tiền có 3 mức: thấp nhất (mọi con 1 sao), cao nhất (mọi con 3 sao) và trung bình (giả định 65% con 1 sao, 30% con 2 sao, 5% con 3 sao).
      </p>
    </Dialog>
  );
}

export function Dialogs() {
  const dialog = useApp((s) => s.dialog);
  if (dialog === "open-session") return <OpenSession />;
  if (dialog === "close-session") return <CloseSession />;
  if (dialog === "price-mode") return <PriceMode />;
  return null;
}
