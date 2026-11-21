import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** What the UI needs to draw the piano roll (mirrors the Rust `ProjectView`). */
export interface ProjectView {
  tempoBpm: number;
  ticksPerBeat: number;
  ticksPerBar: number;
  loopRange: { startTick: number; endTick: number };
  /** The track the piano roll edits, or null if the project has none. */
  trackId: number | null;
  notes: NoteView[];
}

/** Addresses one note in the project (mirrors the Rust `NoteRef`). */
export interface NoteRef {
  clipId: number;
  noteId: number;
}

export const sameNote = (a: NoteRef, b: NoteRef) => a.clipId === b.clipId && a.noteId === b.noteId;

export interface NoteView extends NoteRef {
  pitch: number;
  startTick: number;
  durationTicks: number;
  velocity: number;
}

/** An edit, applied by the Rust core (mirrors `saw_core::Command`). Times are in ticks. */
export type EditCommand =
  | { type: "addNote"; trackId: number; pitch: number; startTick: number; durationTicks: number; velocity: number }
  | { type: "moveNotes"; notes: NoteRef[]; deltaTicks: number; deltaPitch: number }
  | { type: "resizeNotes"; notes: NoteRef[]; deltaTicks: number }
  | { type: "deleteNotes"; notes: NoteRef[] };

/** The project after an edit, and the notes the edit created or changed. */
export interface EditResult {
  project: ProjectView;
  notes: NoteRef[];
}

/** The UI's view of the engine. Audio itself never passes through here. */
export interface Bridge {
  /** Toggle playback; resolves to whether the engine is now playing. */
  toggle(): Promise<boolean>;
  getProject(): Promise<ProjectView>;
  /** Apply an edit in the core; the engine hears it from its next audio block. */
  applyCommand(command: EditCommand): Promise<EditResult>;
  /** Undo the latest edit; `notes` are the ones it brought back or changed. A no-op with nothing to undo. */
  undo(): Promise<EditResult>;
  /** Redo the edit undone last. A no-op with nothing to redo. */
  redo(): Promise<EditResult>;
  /**
   * The notes that start in bars `startBar` to `endBar` (counted from 1), as
   * the text a model reads. Rejects with a readable message on a bad range.
   */
  readRegion(startBar: number, endBar: number): Promise<string>;
  /** The project facts and the selected notes as text, sent with each chat question. */
  chatContext(selection: NoteRef[]): Promise<string>;
  /** The API key stored in the macOS Keychain, or null if none is saved. */
  getApiKey(): Promise<string | null>;
  setApiKey(key: string): Promise<void>;
  /** Subscribe to playhead positions in ticks; returns an unsubscribe function. */
  onPlayhead(callback: (tick: number) => void): () => void;
}

/** The real bridge: it talks to the Rust engine over Tauri IPC. */
export const tauriBridge: Bridge = {
  toggle: () => invoke<boolean>("toggle_playback"),
  getProject: () => invoke<ProjectView>("get_project"),
  applyCommand: (command) => invoke<EditResult>("apply_command", { command }),
  undo: () => invoke<EditResult>("undo"),
  redo: () => invoke<EditResult>("redo"),
  readRegion: (startBar, endBar) => invoke<string>("read_region", { startBar, endBar }),
  chatContext: (selection) => invoke<string>("chat_context", { selection }),
  getApiKey: () => invoke<string | null>("get_api_key"),
  setApiKey: (key) => invoke<void>("set_api_key", { key }),
  onPlayhead(callback) {
    const unlisten = listen<number>("playhead", (event) => callback(event.payload));
    return () => {
      unlisten.then((stop) => stop());
    };
  },
};
