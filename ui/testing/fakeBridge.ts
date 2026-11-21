// The one fake in the UI tests: the bridge, faked at the IPC boundary.
// Everything inside the UI runs for real.

import type { Bridge, EditCommand, EditResult, NoteRef, ProjectView } from "../bridge";

export const emptyProject: ProjectView = {
  tempoBpm: 120,
  ticksPerBeat: 960,
  ticksPerBar: 3_840,
  loopRange: { startTick: 0, endTick: 7_680 },
  trackId: 1,
  notes: [],
};

/**
 * A bridge that records calls instead of calling Rust. `respond` plays the
 * core's part for edits and `respondHistory` for undo/redo; by default the
 * project comes back unchanged.
 */
export function createFakeBridge(project: ProjectView = emptyProject) {
  let playing = false;
  const fake = {
    toggleCalls: 0,
    commands: [] as EditCommand[],
    respond: (_command: EditCommand): EditResult => ({ project, notes: [] }),
    undoCalls: 0,
    redoCalls: 0,
    /** Plays the core's part for undo and redo alike. */
    respondHistory: (): EditResult => ({ project, notes: [] }),
    async toggle() {
      fake.toggleCalls += 1;
      playing = !playing;
      return playing;
    },
    async getProject() {
      return project;
    },
    async applyCommand(command: EditCommand): Promise<EditResult> {
      fake.commands.push(command);
      return fake.respond(command);
    },
    async undo(): Promise<EditResult> {
      fake.undoCalls += 1;
      return fake.respondHistory();
    },
    async redo(): Promise<EditResult> {
      fake.redoCalls += 1;
      return fake.respondHistory();
    },
    regionCalls: [] as { startBar: number; endBar: number }[],
    /** Plays the core's part for `readRegion`; throw to refuse a range. */
    region: (startBar: number, endBar: number): string => `notes in bars ${startBar} to ${endBar}`,
    contextCalls: [] as NoteRef[][],
    /** The stored API key; null means none saved yet. */
    apiKey: "test-key" as string | null,
    async readRegion(startBar: number, endBar: number): Promise<string> {
      fake.regionCalls.push({ startBar, endBar });
      return fake.region(startBar, endBar);
    },
    async chatContext(selection: NoteRef[]) {
      fake.contextCalls.push(selection);
      return selection.length === 0 ? "Nothing is selected." : `Selected: ${selection.length} notes`;
    },
    async getApiKey(): Promise<string | null> {
      return fake.apiKey;
    },
    async setApiKey(key: string) {
      fake.apiKey = key;
    },
    onPlayhead() {
      return () => {};
    },
  } satisfies Bridge & Record<string, unknown>;
  return fake;
}
