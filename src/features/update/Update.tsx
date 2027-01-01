import { Button, Dialog } from "../../components/ui/kit";
import { useUpdate } from "../../stores/update";

const MB = 1024 * 1024;

function dateText(d: string | null) {
  if (!d) return null;
  const [y, m, day] = d.split("-");
  return `${day}/${m}/${y}`;
}

function progressText(done: number, total: number | null) {
  return total
    ? `Đang tải… ${(done / MB).toFixed(1)} / ${(total / MB).toFixed(1)} MB`
    : `Đang tải… ${(done / MB).toFixed(1)} MB`;
}

/** "Có bản mới" dialog: shows the new version and its notes, installs on request. */
export function UpdateDialog() {
  const { open, info, state, progress, error, install, setOpen } = useUpdate();
  if (!open || !info) return null;
  const installing = state === "installing";
  const pct = progress?.total ? Math.min(100, Math.round((progress.done / progress.total) * 100)) : null;
  const close = () => { if (!installing) setOpen(false); };
  return (
    <Dialog title={`Có bản mới: PetitLens ${info.version}`} onClose={close} width={500}
      footer={
        <>
          <Button onClick={close} disabled={installing}>Để sau</Button>
          <Button variant="primary" onClick={() => void install()} disabled={installing}>
            {installing ? "Đang cập nhật…" : state === "error" ? "Thử lại" : "Cập nhật"}
          </Button>
        </>
      }>
      <p className="text-[13px] text-ink2">
        Bạn đang dùng bản {info.current}.{dateText(info.date) && ` Bản ${info.version} phát hành ngày ${dateText(info.date)}.`}
      </p>
      {info.notes && (
        <div className="mt-3 max-h-56 overflow-y-auto whitespace-pre-wrap rounded-[12px] bg-surface2 px-4 py-3 text-[13px] leading-relaxed">
          {info.notes}
        </div>
      )}
      {installing ? (
        <div className="mt-4">
          <div className="text-[13px] text-ink2">{progress ? progressText(progress.done, progress.total) : "Đang chuẩn bị…"}</div>
          <div className="mt-2 h-1.5 overflow-hidden rounded-full bg-surface2">
            <div className="h-full rounded-full bg-brand transition-all" style={{ width: `${pct ?? 15}%` }} />
          </div>
          <p className="mt-2 text-[12px] text-ink2">Tải xong app sẽ tự đóng, cài bản mới rồi mở lại. Dữ liệu câu cá vẫn giữ nguyên.</p>
        </div>
      ) : (
        <p className="mt-3 text-[12px] text-ink2">
          App tải bộ cài, kiểm tra chữ ký rồi cài đè lên bản hiện tại và tự mở lại. Dữ liệu câu cá vẫn giữ nguyên.
        </p>
      )}
      {state === "error" && error && <p className="mt-3 text-[13px] text-warning">Chưa cập nhật được: {error}</p>}
    </Dialog>
  );
}

/** Small pill in the page header while a newer version waits. */
export function UpdateChip() {
  const { info, state, setOpen } = useUpdate();
  if (!info || (state !== "available" && state !== "installing" && state !== "error")) return null;
  return (
    <button onClick={() => setOpen(true)} title="Xem bản cập nhật"
      className="flex h-[30px] items-center gap-1.5 rounded-full bg-brand px-3 text-[13px] font-medium text-on-brand ring-1 ring-brand hover:brightness-105">
      <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round"><path d="M12 4v11m0 0-4-4m4 4 4-4M5 20h14" /></svg>
      Có bản mới {info.version}
    </button>
  );
}
