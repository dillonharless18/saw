// The one fake in the UI tests: the bridge, faked at the IPC boundary.
// Everything inside the UI runs for real.

import type { AcceptResult, Bridge, EditCommand, Hearing, EditResult, NoteRef, ProjectView, ProposalView, WriteResult } from "../bridge";

export const emptyProject: ProjectView = {
  tempoBpm: 120,
  ticksPerBeat: 960,
  ticksPerBar: 3_840,
  loopRange: { startTick: 0, endTick: 7_680 },
  trackId: 1,
  notes: [],
  proposal: null,
};

export interface WriteCall {
  track: string;
  startBar: number;
  endBar: number;
  notes: string;
}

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
    /** How many times the project was fetched. */
    projectCalls: 0,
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
      fake.projectCalls += 1;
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
    writeCalls: [] as WriteCall[],
    /** The proposal the next `writeNotes` opens; ids count up from 1. Throw from `refuseWrite` to refuse instead. */
    nextProposal: { range: { startTick: 0, endTick: 3_840 }, removed: [], added: [] } as Omit<
      ProposalView,
      "id" | "hearing"
    >,
    /** The proposal the fake core holds open, as the real one would. */
    openProposal: null as ProposalView | null,
    /** The sides `hear` was asked for. */
    hearCalls: [] as Hearing[],
    proposalsOpened: 0,
    refuseWrite: null as string | null,
    /** The proposal ids `acceptProposal` was called with. */
    acceptCalls: [] as number[],
    rejectCalls: 0,
    /** Plays the core's part for accepting: by default the project comes back unchanged, proposal gone. */
    respondAccept: (): AcceptResult => ({ project, notes: [], accepted: true }),
    async writeNotes(track: string, startBar: number, endBar: number, notes: string): Promise<WriteResult> {
      fake.writeCalls.push({ track, startBar, endBar, notes });
      // Tauri rejects with the command's error string.
      if (fake.refuseWrite !== null) throw fake.refuseWrite;
      fake.proposalsOpened += 1;
      // A new proposal is heard straight away, as in the core.
      const proposal: ProposalView = { id: fake.proposalsOpened, ...fake.nextProposal, hearing: "proposal" };
      fake.openProposal = proposal;
      return { summary: `Proposed ${proposal.added.length} notes.`, project: { ...project, proposal } };
    },
    async acceptProposal(id: number): Promise<AcceptResult> {
      fake.acceptCalls.push(id);
      fake.openProposal = null;
      return fake.respondAccept();
    },
    async rejectProposal(): Promise<ProjectView> {
      fake.rejectCalls += 1;
      fake.openProposal = null;
      return project;
    },
    async hear(side: Hearing): Promise<ProjectView> {
      fake.hearCalls.push(side);
      if (fake.openProposal) fake.openProposal = { ...fake.openProposal, hearing: side };
      return { ...project, proposal: fake.openProposal };
    },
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
