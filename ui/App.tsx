import { useCallback, useEffect, useState } from "react";

import { PianoRoll } from "./pianoRoll/PianoRoll";
import {
  sameNote,
  type EditCommand,
  type EditResult,
  type NoteRef,
  type ProjectView,
  type Transport,
} from "./transport";

/** Grid steps in ticks (PPQ 960). */
const GRID_OPTIONS = [
  { label: "1/4", ticks: 960 },
  { label: "1/8", ticks: 480 },
  { label: "1/16", ticks: 240 },
  { label: "1/32", ticks: 120 },
];
const DEFAULT_GRID = 240;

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
  // The selected notes. Lives here, not in the piano roll, so other features
  // (chat scoping) can read it.
  const [selection, setSelection] = useState<NoteRef[]>([]);
  const [grid, setGrid] = useState(DEFAULT_GRID);

  useEffect(() => {
    transport.getProject().then(setProject);
    return transport.onPlayhead(setPlayheadTick);
  }, [transport]);

  const toggle = useCallback(() => {
    transport.toggle().then(setPlaying);
  }, [transport]);

  /** Redraw from the project the core returns after an edit, an undo or a redo. */
  const show = useCallback((result: Promise<EditResult>) => {
    result
      .then(({ project, notes }) => {
        setProject(project);
        // Select what the change created, brought back or changed; otherwise keep whatever survived it.
        setSelection((current) =>
          notes.length > 0 ? notes : current.filter((s) => project.notes.some((n) => sameNote(n, s))),
        );
      })
      .catch((error) => console.error("edit rejected:", error));
  }, []);

  /** Send an edit to the core. */
  const edit = useCallback((command: EditCommand) => show(transport.applyCommand(command)), [transport, show]);

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if (isTextEntry(event.target)) return;
      // The Mac delete key reports itself as Backspace.
      if (event.key === "Delete" || event.key === "Backspace") {
        if (selection.length === 0) return;
        event.preventDefault();
        edit({ type: "deleteNotes", notes: selection });
        return;
      }
      if (event.metaKey && event.key.toLowerCase() === "z") {
        event.preventDefault();
        show(event.shiftKey ? transport.redo() : transport.undo());
        return;
      }
      if (event.key === "Escape") {
        setSelection([]);
        return;
      }
      if (event.code !== "Space") return;
      // Also stops browsers "clicking" a focused button on Space.
      event.preventDefault();
      if (event.repeat) return;
      toggle();
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [transport, toggle, edit, show, selection]);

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
        {selection.length > 0 && (
          <p className="muted" style={{ margin: 0 }}>
            {selection.length} {selection.length === 1 ? "note" : "notes"} selected
          </p>
        )}
        <label className="muted" style={{ marginLeft: "auto" }}>
          Grid{" "}
          <select aria-label="Grid" value={grid} onChange={(e) => setGrid(Number(e.target.value))}>
            {GRID_OPTIONS.map((o) => (
              <option key={o.ticks} value={o.ticks}>
                {o.label}
              </option>
            ))}
          </select>
        </label>
        {project && (
          <p className="muted" style={{ margin: 0 }}>
            {project.tempoBpm} bpm
          </p>
        )}
      </header>
      {project && (
        <PianoRoll
          project={project}
          playheadTick={playheadTick}
          selection={selection}
          grid={grid}
          onEdit={edit}
          onSelect={setSelection}
        />
      )}
    </main>
  );
}
