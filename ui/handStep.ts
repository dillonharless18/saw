import type { Bridge, EditCommand, EditResult, Sound, StepId, TrackId } from "./bridge";

export type HandStep =
  | { type: "command"; command: EditCommand }
  | { type: "commands"; commands: EditCommand[] }
  | { type: "undo" }
  | { type: "redo" }
  | { type: "undoStep"; step: StepId }
  | { type: "addTrack"; sound: Sound }
  | { type: "duplicateTrack"; trackId: TrackId };

export const commandStep = (command: EditCommand): HandStep => ({ type: "command", command });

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
  }
}
