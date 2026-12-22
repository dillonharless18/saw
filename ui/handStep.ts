import type { Bridge, EditCommand, EditResult, HandStep, ProposalId } from "./bridge";

export const commandStep = (command: EditCommand): HandStep => ({ type: "command", command });

export const commandsStep = (commands: readonly EditCommand[]): HandStep =>
  commands.length === 1 ? commandStep(commands[0]) : { type: "commands", commands: [...commands] };

export function sendHandStep(bridge: Bridge, step: HandStep): Promise<EditResult> {
  switch (step.type) {
    case "command":
      return bridge.applyCommand(step.command);
    case "commands":
      return bridge.applyCommands(step.commands);
    case "undo":
      return bridge.undo();
    case "redo":
      return bridge.redo();
    case "undoStep":
      return bridge.undoStep(step.step);
    case "addTrack":
      return bridge.addTrack(step.sound);
    case "duplicateTrack":
      return bridge.duplicateTrack(step.trackId);
    case "newBus":
      return bridge.newBus(step.trackIds);
    case "importAudio":
      return bridge.importAudio(step.pick, step.trackId, step.bar);
  }
}

export interface AskFirst {
  askingIsOn(): boolean;
  openProposal(): ProposalId | null;
  toDiscard(): Promise<boolean>;
}

export const KEPT_THE_PROPOSAL: unknown = Object.freeze(new Error("the user kept the open proposal, so the step was not sent"));

export const keptTheProposal = (error: unknown): boolean => error === KEPT_THE_PROPOSAL;

const wouldSetItAside = async (bridge: Bridge, step: HandStep, ask: AskFirst) =>
  ask.askingIsOn() && ask.openProposal() !== null && (await bridge.wouldSetAside(step));

export const askingFirst =
  (bridge: Bridge, ask: AskFirst) =>
  async (step: HandStep): Promise<EditResult> => {
    const askedAbout = ask.openProposal();
    const changedSince = () => ask.openProposal() !== askedAbout;
    const setsItAside = await wouldSetItAside(bridge, step, ask);
    if (changedSince()) return askingFirst(bridge, ask)(step);
    if (setsItAside) {
      if (!(await ask.toDiscard())) throw KEPT_THE_PROPOSAL;
      if (changedSince()) return askingFirst(bridge, ask)(step);
    }
    return sendHandStep(bridge, step);
  };

export function inTurn<Step, Made>(send: (step: Step) => Promise<Made>): (step: Step) => Promise<Made> {
  let before: Promise<unknown> | undefined;
  return (step) => {
    const sendIt = () => send(step);
    const sent = before ? before.then(sendIt, sendIt) : sendIt();
    const settled = sent.then(
      () => undefined,
      () => undefined,
    );
    before = settled;
    void settled.then(() => {
      if (before === settled) before = undefined;
    });
    return sent;
  };
}
