import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** What the UI needs to draw the piano roll (mirrors the Rust `ProjectView`). */
export interface ProjectView {
  tempoBpm: number;
  ticksPerBeat: number;
  ticksPerBar: number;
  loopRange: { startTick: number; endTick: number };
  notes: NoteView[];
}

export interface NoteView {
  pitch: number;
  startTick: number;
  durationTicks: number;
  velocity: number;
}

/** The UI's view of the engine. Audio itself never passes through here. */
export interface Transport {
  /** Toggle playback; resolves to whether the engine is now playing. */
  toggle(): Promise<boolean>;
  getProject(): Promise<ProjectView>;
  /** Subscribe to playhead positions in ticks; returns an unsubscribe function. */
  onPlayhead(callback: (tick: number) => void): () => void;
}

/** The real transport: talks to the Rust engine over Tauri IPC. */
export const tauriTransport: Transport = {
  toggle: () => invoke<boolean>("toggle_playback"),
  getProject: () => invoke<ProjectView>("get_project"),
  onPlayhead(callback) {
    const unlisten = listen<number>("playhead", (event) => callback(event.payload));
    return () => {
      unlisten.then((stop) => stop());
    };
  },
};
