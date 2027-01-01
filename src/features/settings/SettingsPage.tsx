import { useEffect, useState } from "react";
import { api } from "../../services/ipc";
import { useApp, type Theme } from "../../stores/app";
import { modeString, parseMode, type ModeParts } from "../../lib/format";
import { Button, Card, CardTitle, Pill, Segmented, Toggle } from "../../components/ui/kit";
import { OPACITY_KEY, readOpacity } from "../overlay/Overlay";
import { PriceModePicker } from "../sessions/dialogs";
import { useUpdate } from "../../stores/update";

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
          Mỗi số tiền có 3 mức: thấp nhất (mọi con 1 sao), trung bình (tỷ lệ sao giả định 65% 1 sao, 30% 2 sao, 5% 3 sao)
          và cao nhất (mọi con 3 sao). Giá 2 sao bằng giá 1 sao ×1,1, giá 3 sao ×1,3.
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
          <p className="text-[13px] text-ink2">Cửa sổ nhỏ luôn nằm trên game, hiện lượt câu đang mở, lượt tự động mới nhất hoặc cả ngày: số cá, tiền, tốc độ, thời gian và 3 con vừa câu. Kéo thanh tiêu đề để di chuyển, app nhớ vị trí. Bật nhanh từ nút ở đầu trang hoặc menu khay.</p>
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
            Hình cá không nằm trong bộ cài mà được tải về một lần sau khi cài
            {images?.size ? ` (gói ${(images.size / 1048576).toFixed(1)} MB, kiểm tra mã SHA-256 trước khi dùng)` : ""}.
            Chưa có hình thì app vẫn đếm bình thường, chỉ hiện biểu tượng cá đơn giản.
          </p>
          {images?.error && <p className="mt-2 text-[12px] text-warning">{images.error}</p>}
          {images && (images.state === "missing" || images.state === "error") && (
            <Button className="mt-3" size="md" onClick={() => void api.imagesDownload()}>Tải hình cá</Button>
          )}
          {images?.state === "unavailable" && <p className="mt-2 text-[12px] text-muted">Bản này chưa có địa chỉ tải gói hình.</p>}
        </Card>
        <Card>
          <CardTitle right={<Toggle checked={upd.auto} onChange={upd.setAuto} />}>Cập nhật</CardTitle>
          <p className="text-[13px] text-ink2">
            Đang dùng PetitLens {upd.version || "…"}. Khi bật, app hỏi GitHub có bản mới không lúc mở app và 6 giờ một lần.
            Có bản mới thì app hỏi bạn trước khi cập nhật.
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
        <Card>
          <CardTitle>Game</CardTitle>
          <ul className="flex flex-col gap-2 text-[13px] text-ink2">
            <li>App đọc màn hình của cửa sổ <b className="text-ink">PetitPlanet.exe</b>, không gửi phím hay chuột vào game.</li>
            <li>Nên để game ở chế độ <b className="text-ink">Toàn màn hình (Không viền)</b>. Ở chế độ Cửa sổ vẫn đếm cá nhưng không đọc được UID.</li>
            <li>Game ở phía sau cửa sổ khác vẫn đếm được. Game thu nhỏ thì tạm dừng.</li>
            <li>Đóng cửa sổ app thì app vẫn chạy ở khay hệ thống. Thoát hẳn bằng menu chuột phải ở khay.</li>
            {status?.uid && <li>UID đọc được gần nhất: ···{status.uid.slice(-3)}</li>}
          </ul>
        </Card>
        <Card>
          <CardTitle>Ngày chơi và lượt câu</CardTitle>
          <ul className="flex flex-col gap-2 text-[13px] text-ink2">
            <li>Ngày chơi bắt đầu lúc 06:00. Cá câu lúc 2 giờ sáng tính vào ngày hôm trước.</li>
            <li>App tự chia cá thành các lượt tự động: nghỉ hơn 5 phút thì sang lượt mới. Thời gian câu cộng các khoảng giữa hai con liên tiếp và 30 giây cho con đầu tiên.</li>
            <li>Lượt câu bạn tự mở tính theo giờ đồng hồ, từ lúc mở đến lúc kết thúc.</li>
          </ul>
        </Card>
      </div>
    </div>
  );
}
