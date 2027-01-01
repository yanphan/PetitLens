import { useEffect, useState } from "react";
import { api } from "../../services/ipc";
import { useApp, type Theme } from "../../stores/app";
import { modeString, parseMode, type ModeParts } from "../../lib/format";
import { Button, Card, CardTitle, Pill, Segmented, Toggle } from "../../components/ui/kit";
import { OPACITY_KEY, readOpacity } from "../overlay/Overlay";
import { PriceModePicker } from "../sessions/dialogs";
import { useUpdate } from "../../stores/update";
import { askDeleteAll } from "../records";
import { IconTrash } from "../../components/ui/icons";

export default function SettingsPage() {
  const { theme, setTheme, bump, toast, status, overlay, images } = useApp();
  const upd = useUpdate();
  const [opacity, setOpacity] = useState(readOpacity);
  const [mode, setMode] = useState<ModeParts | null>(null);
  const [saved, setSaved] = useState<string | null>(null);
  useEffect(() => { api.priceMode().then((m) => { setSaved(m); setMode(parseMode(m)); }).catch(console.error); }, []);
  const dirty = mode && saved !== modeString(mode);
  const save = async () => {
    if (!mode) return;
    await api.setPriceMode(modeString(mode));
    setSaved(modeString(mode));
    bump();
    toast("Đã lưu cách tính tiền");
  };
  return (
    <div className="grid max-w-[1000px] grid-cols-2 gap-5">
      <Card>
        <CardTitle right={<Button variant="primary" size="md" disabled={!dirty} onClick={save}>Lưu</Button>}>Cách tính tiền</CardTitle>
        {mode && <PriceModePicker value={mode} onChange={setMode} />}
        <p className="mt-3 text-[12px] text-muted">
          App không đọc được số sao của cá, nên mỗi số tiền có 3 mức: thấp nhất (mọi con 1 sao), cao nhất (mọi con 3 sao)
          và trung bình (giả định 65% con 1 sao, 30% con 2 sao, 5% con 3 sao).
        </p>
      </Card>
      <div className="flex flex-col gap-5">
        <Card>
          <CardTitle>Giao diện</CardTitle>
          <Segmented<Theme> value={theme} onChange={setTheme}
            options={[{ value: "system", label: "Theo Windows" }, { value: "light", label: "Sáng" }, { value: "dark", label: "Tối" }]} />
        </Card>
        <Card>
          <CardTitle right={<Toggle checked={overlay} onChange={(v) => void api.overlaySet(v)} />}>Mini Overlay</CardTitle>
          <p className="text-[13px] text-ink2">Khung nhỏ luôn nổi trên game, hiện số cá, tiền và 3 con vừa câu. Kéo thanh trên cùng để di chuyển khung.</p>
          <label className="mt-3 flex items-center gap-3 text-[13px] text-ink2">
            Độ đậm nền
            <input type="range" min={40} max={100} step={5} value={opacity} className="flex-1 accent-[var(--brand)]"
              onChange={(e) => { const v = Number(e.target.value); setOpacity(v); localStorage.setItem(OPACITY_KEY, String(v)); }} />
            <span className="w-10 text-right tabular text-ink">{opacity}%</span>
          </label>
        </Card>
        <Card>
          <CardTitle right={images && (images.state === "ready" ? <Pill tone="success">Đã có</Pill>
            : images.state === "downloading" ? <Pill tone="brand">Đang tải</Pill>
              : images.state === "error" ? <Pill tone="warning">Lỗi</Pill> : <Pill tone="muted">Chưa có</Pill>)}>
            Hình cá
          </CardTitle>
          <p className="text-[13px] text-ink2">
            Hình cá được tải về một lần sau khi cài{images?.size ? ` (${(images.size / 1048576).toFixed(1)} MB)` : ""}.
            Chưa có hình thì app vẫn đếm cá bình thường.
          </p>
          {images?.error && <p className="mt-2 text-[12px] text-warning">{images.error}</p>}
          {images && (images.state === "missing" || images.state === "error") && (
            <Button className="mt-3" size="md" onClick={() => void api.imagesDownload()}>Tải hình cá</Button>
          )}
          {images?.state === "unavailable" && <p className="mt-2 text-[12px] text-muted">Bản này không tải được hình cá.</p>}
        </Card>
        <Card>
          <CardTitle right={<Toggle checked={upd.auto} onChange={upd.setAuto} />}>Cập nhật</CardTitle>
          <p className="text-[13px] text-ink2">
            Đang dùng PetitLens {upd.version || "…"}. Khi bật, app kiểm tra bản mới mỗi lần bạn mở cửa sổ này (và 6 giờ một lần nếu để mở), rồi hỏi bạn trước khi cập nhật.
          </p>
          <div className="mt-3 flex items-center gap-3">
            <Button size="md" disabled={upd.state === "checking" || upd.state === "installing"} onClick={() => void upd.check(true)}>
              {upd.state === "checking" ? "Đang kiểm tra…" : "Kiểm tra cập nhật"}
            </Button>
            <span className="text-[12px] text-ink2">
              {upd.state === "none" && "Bạn đang dùng bản mới nhất."}
              {upd.state === "available" && upd.info && `Có bản ${upd.info.version}.`}
              {upd.state === "error" && `Chưa kiểm tra được: ${upd.error ?? "lỗi không rõ"}`}
            </span>
          </div>
        </Card>
        <Autostart />
        <Card>
          <CardTitle>Game</CardTitle>
          <ul className="flex flex-col gap-2 text-[13px] text-ink2">
            <li>App chỉ nhìn màn hình game, không bấm phím hay chuột thay bạn.</li>
            <li>Nên để game ở chế độ <b className="text-ink">Toàn màn hình</b>. Chế độ Cửa sổ vẫn đếm được cá nhưng không đọc được UID.</li>
            <li>Game bị cửa sổ khác che vẫn đếm được. Game thu nhỏ thì app tạm dừng.</li>
                        {status?.uid && <li>UID đọc được gần nhất: ···{status.uid.slice(-3)}</li>}
          </ul>
        </Card>
        <Card>
          <CardTitle>Ngày chơi và lượt câu</CardTitle>
          <ul className="flex flex-col gap-2 text-[13px] text-ink2">
            <li>Ngày chơi bắt đầu lúc 06:00. Cá câu lúc 2 giờ sáng tính vào ngày hôm trước.</li>
            <li>Lượt tự động: app tự chia các lần câu, nghỉ hơn 5 phút thì tính sang lượt mới. Thời gian câu chỉ tính lúc đang câu.</li>
            <li>Lượt câu: do bạn tự mở và kết thúc, tính theo giờ đồng hồ. Quên kết thúc thì lượt tự kết thúc lúc 06:00.</li>
          </ul>
        </Card>
        <Card>
          <CardTitle>Dữ liệu</CardTitle>
          <p className="text-[13px] text-ink2">
            Dữ liệu chỉ lưu trên máy này. Muốn xóa một con cá hay một lượt, rê chuột vào dòng đó trong Thống kê hoặc Lượt câu rồi bấm biểu tượng thùng rác.
          </p>
          <Button className="mt-3" size="md" variant="danger-outline" onClick={askDeleteAll}><IconTrash size={14} /> Xóa toàn bộ dữ liệu câu cá</Button>
        </Card>
      </div>
    </div>
  );
}

function Autostart() {
  const [on, setOn] = useState<boolean | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => { api.autostartEnabled().then(setOn).catch(() => setOn(false)); }, []);
  const change = async (next: boolean) => {
    setError(null);
    try {
      await api.autostartSet(next);
      setOn(next);
    } catch (e) {
      setError(String(e));
    }
  };
  return (
    <Card>
      <CardTitle right={<Toggle checked={!!on} onChange={(v) => void change(v)} />}>Chạy ngầm</CardTitle>
      <p className="text-[13px] text-ink2">
        Bật để app tự chạy ngầm khi mở máy, chỉ hiện biểu tượng nhỏ ở khay hệ thống (góc phải thanh tác vụ). Mở game là app tự đếm, không cần mở cửa sổ này.
      </p>
      <p className="mt-2 text-[12px] text-muted">
        Đóng cửa sổ thì app vẫn chạy ở khay. Bấm biểu tượng ở khay để mở lại, chuột phải rồi chọn Thoát để tắt hẳn.
      </p>
      {error && <p className="mt-2 text-[12px] text-danger">{error}</p>}
    </Card>
  );
}
