// Deleting records: the confirm dialog and the questions asked before each delete.
import { useState } from "react";
import { api } from "../services/ipc";
import { useApp } from "../stores/app";
import { clock, dayKeyText, dayMonth, num } from "../lib/format";
import { Button, Dialog } from "../components/ui/kit";
import { IconTrash } from "../components/ui/icons";
import type { AutoSession, Catch, Manual } from "../services/types";

const toast = (text: string) => useApp.getState().toast(text);
const ask = useApp.getState().ask;

export function askDeleteCatch(c: Catch) {
  ask({
    title: "Xóa con cá này?",
    body: `${c.name}, câu lúc ${clock(c.at)} ngày ${dayMonth(c.at)}. Con cá sẽ không còn được tính trong thống kê và lượt câu.`,
    action: "Xóa",
    run: async () => { await api.deleteCatch(c.id); toast(`Đã xóa ${c.name}`); },
  });
}

export function askDeleteAuto(a: Pick<AutoSession, "id" | "dayKey" | "startedAt" | "endedAt" | "catches">, after?: () => void) {
  ask({
    title: `Xóa lượt tự động #${a.id}?`,
    body: `Lượt ngày ${dayKeyText(a.dayKey)}, ${clock(a.startedAt)} – ${clock(a.endedAt)}. Cả ${num(a.catches)} con cá trong lượt này sẽ bị xóa khỏi thống kê.`,
    action: `Xóa lượt và ${num(a.catches)} con`,
    run: async () => { const n = await api.deleteAutoSession(a.id); toast(`Đã xóa lượt #${a.id} và ${n} con cá`); after?.(); },
  });
}

export function askDeleteManual(m: Pick<Manual, "id" | "label">, after?: () => void) {
  ask({
    title: `Xóa lượt câu “${m.label}”?`,
    body: "Chỉ xóa lượt câu này. Cá câu trong lượt vẫn được tính trong thống kê ngày.",
    action: "Xóa lượt câu",
    run: async () => { await api.deleteManual(m.id); toast(`Đã xóa lượt câu ${m.label}`); after?.(); },
  });
}

export function askDeleteAll() {
  ask({
    title: "Xóa toàn bộ dữ liệu câu cá?",
    body: "Mọi con cá, lượt tự động và lượt câu đã ghi sẽ bị xóa và không khôi phục được. Cài đặt vẫn giữ nguyên.",
    action: "Xóa toàn bộ",
    run: async () => { await api.deleteAllFishing(); toast("Đã xóa toàn bộ dữ liệu câu cá"); },
  });
}

export function ConfirmDialog() {
  const { confirm, ask: set } = useApp();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  if (!confirm) return null;
  const close = () => { if (!busy) { set(null); setError(null); } };
  const run = async () => {
    setBusy(true);
    try {
      await confirm.run();
      set(null);
      setError(null);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };
  return (
    <Dialog title={confirm.title} onClose={close}
      footer={<><Button onClick={close} disabled={busy}>Huỷ</Button>
        <Button variant="danger" onClick={() => void run()} disabled={busy}><IconTrash size={14} /> {confirm.action}</Button></>}>
      <p className="text-[14px] text-ink2">{confirm.body}</p>
      {error && <p className="mt-3 text-[13px] text-danger">Không xóa được: {error}</p>}
    </Dialog>
  );
}
