// A fish icon from the downloaded image pack, or a plain fish glyph while the pack is missing.
import { useState } from "react";
import { fishImage } from "../../services/ipc";
import { useApp } from "../../stores/app";
import { IconFish } from "./icons";

export function FishPicture({ itemId, className, fallbackSize = 20 }: { itemId: number; className?: string; fallbackSize?: number }) {
  const ready = useApp((s) => s.images?.state === "ready");
  const [failed, setFailed] = useState(false);
  if (!ready || failed) return <IconFish size={fallbackSize} className="text-muted" />;
  return <img src={fishImage(itemId)} alt="" draggable={false} loading="lazy" onError={() => setFailed(true)} className={className} />;
}
