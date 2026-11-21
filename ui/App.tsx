import { useCallback, useEffect, useState } from "react";

import { PianoRoll } from "./pianoRoll/PianoRoll";
import type { ProjectView, Transport } from "./transport";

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
  const [project, setProject] = useState<ProjectView | null>(null);
  const [playheadTick, setPlayheadTick] = useState(0);

  useEffect(() => {
    transport.getProject().then(setProject);
    return transport.onPlayhead(setPlayheadTick);
  }, [transport]);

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
    <main style={{ display: "flex", flexDirection: "column", height: "100%" }}>
      <header
        style={{
          display: "flex",
          alignItems: "center",
          gap: 12,
          padding: "10px 16px",
          background: "var(--surface)",
          borderBottom: "1px solid var(--border)",
        }}
      >
        <button type="button" className="primary" onClick={toggle}>
          {playing ? "Stop" : "Play"}
        </button>
        <p className="muted" style={{ margin: 0 }}>
          {playing ? "Playing" : "Stopped"}
        </p>
        {project && (
          <p className="muted" style={{ margin: 0, marginLeft: "auto" }}>
            {project.tempoBpm} bpm
          </p>
        )}
      </header>
      {project && <PianoRoll project={project} playheadTick={playheadTick} />}
    </main>
  );
}
