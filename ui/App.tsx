import { useCallback, useEffect, useState } from "react";

import type { Transport } from "./transport";

/** Elements where Space must keep its normal typing meaning. */
function isTextEntry(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target.isContentEditable) return true;
  if (target instanceof HTMLTextAreaElement) return true;
  if (target instanceof HTMLInputElement) {
    return !["button", "checkbox", "radio", "range", "submit", "reset"].includes(target.type);
  }
  return false;
}

export default function App({ transport }: { transport: Transport }) {
  const [playing, setPlaying] = useState(false);

  const toggle = useCallback(() => {
    transport.toggle().then(setPlaying);
  }, [transport]);

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if (event.code !== "Space") return;
      if (isTextEntry(event.target)) return;
      // Also stops browsers "clicking" a focused button on Space.
      event.preventDefault();
      if (event.repeat) return;
      toggle();
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [toggle]);

  return (
    <main style={{ display: "flex", alignItems: "center", gap: 12, padding: 16 }}>
      <button type="button" className="primary" onClick={toggle}>
        {playing ? "Stop" : "Play"}
      </button>
      <p className="muted" style={{ margin: 0 }}>
        {playing ? "Playing" : "Stopped"}
      </p>
    </main>
  );
}
