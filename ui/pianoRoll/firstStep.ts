import { withKey } from "../appKeys";
import type { ProjectView } from "../bridge";

export const FIRST_STEP_HINT = `${withKey("Draw with Pencil", "togglePencil")}, play your keyboard, or ask Claude`;

export interface FirstStepRoll {
  project: Pick<ProjectView, "notes" | "proposal">;
  onPads: boolean;
  audio: boolean;
  gestureUnderWay: boolean;
}

const proposesNotes = (project: FirstStepRoll["project"]) => project.proposal?.parts.some((part) => part.added.length > 0) ?? false;

export const showsFirstStep = ({ project, onPads, audio, gestureUnderWay }: FirstStepRoll): boolean =>
  !onPads && !audio && !gestureUnderWay && project.notes.length === 0 && !proposesNotes(project);
