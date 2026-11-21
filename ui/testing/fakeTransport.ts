// The one fake in the UI tests: the transport, faked at the IPC boundary.
// Everything inside the UI runs for real.

import type { EditCommand, EditResult, ProjectView, Transport } from "../transport";

export const emptyProject: ProjectView = {
  tempoBpm: 120,
  ticksPerBeat: 960,
  ticksPerBar: 3_840,
  loopRange: { startTick: 0, endTick: 7_680 },
  trackId: 1,
  notes: [],
};

/**
 * A transport that records calls instead of calling Rust. `respond` plays the
 * core's part for edits and `respondHistory` for undo/redo; by default the
 * project comes back unchanged.
 */
export function createFakeTransport(project: ProjectView = emptyProject) {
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
    onPlayhead() {
      return () => {};
    },
  } satisfies Transport & Record<string, unknown>;
  return fake;
}
