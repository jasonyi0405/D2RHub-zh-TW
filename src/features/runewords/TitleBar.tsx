import { useEffect, useLayoutEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Copy, Minus, Square, X } from "lucide-react";
import type { RunewordCopy } from "./copy";

/** Windows 10 cannot round a native frame, so this window draws its own. */
export function TitleBar({ title, copy }: { title: string; copy: RunewordCopy }) {
  const [maximized, setMaximized] = useState(false);
  useEffect(() => {
    // Also covers a double click on the bar, Win+arrow and dragging to a screen edge.
    const update = () => void getCurrentWindow().isMaximized().then(setMaximized)
      .catch((error) => console.warn("Failed to read the tracker window state:", error));
    update();
    window.addEventListener("resize", update);
    return () => window.removeEventListener("resize", update);
  }, []);
  // Together with the button, so no frame shows one without the other.
  useLayoutEffect(() => {
    document.body.classList.toggle("runeword-frame", !maximized);
    return () => document.body.classList.remove("runeword-frame");
  }, [maximized]);
  const run = (action: Promise<void>) => void action.catch((error) => console.warn("Tracker window action failed:", error));
  return (
    <div className="runeword-titlebar" data-tauri-drag-region="deep" data-i18n-skip>
      <img src="/logo.png" alt="" draggable={false} />
      <span>{title}</span>
      <button type="button" aria-label={copy.minimize} title={copy.minimize} onClick={() => run(getCurrentWindow().minimize())}>
        <Minus size={15} aria-hidden="true" />
      </button>
      <button type="button" aria-label={maximized ? copy.restore : copy.maximize} title={maximized ? copy.restore : copy.maximize}
        onClick={() => run(getCurrentWindow().toggleMaximize())}>
        {maximized ? <Copy size={13} aria-hidden="true" /> : <Square size={12} aria-hidden="true" />}
      </button>
      <button type="button" className="runeword-close" aria-label={copy.close} title={copy.close} onClick={() => run(getCurrentWindow().close())}>
        <X size={16} aria-hidden="true" />
      </button>
    </div>
  );
}
