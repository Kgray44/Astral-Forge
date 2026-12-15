import { useEffect, useState } from "react";
import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Copy, Minus, Square, X } from "lucide-react";

const desktop = isTauri() ? getCurrentWindow() : null;

export function WindowControls({ opening = false }) {
  const [maximized, setMaximized] = useState(false);
  useEffect(() => {
    if (!desktop) return;
    const current = desktop;
    let generation = 0;
    function sync() {
      const id = ++generation;
      current.isMaximized().then((v) => {
        if (id === generation) setMaximized(v);
      });
    }
    sync();
    window.addEventListener("resize", sync);
    return () => {
      generation++;
      window.removeEventListener("resize", sync);
    };
  }, []);
  if (!desktop) return null;
  const action = maximized ? "Restore" : "Maximize";
  return (
    <div className={opening ? "caption opening" : "caption"} data-tauri-drag-region="">
      <button aria-label="Minimize" title="Minimize" onClick={() => desktop.minimize()}>
        <Minus />
      </button>
      <button aria-label={action} title={action} onClick={() => desktop.toggleMaximize()}>
        {maximized ? <Copy /> : <Square />}
      </button>
      <button aria-label="Close to tray" title="Close to tray" onClick={() => desktop.close()}>
        <X />
      </button>
    </div>
  );
}
