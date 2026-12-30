import { asksFirst, type EditCommand, type ProjectView, type TrackView } from "../bridge";
import { commandStep, sendHandStep } from "../handStep";
import type { CheckRun } from "./checkRun";

const FOUR_FOUR = { numerator: 4, denominator: 4 };

export function sure(holds: boolean, otherwise: string): asserts holds {
  if (!holds) throw new Error(otherwise);
}

export function trackAt(project: ProjectView, place: number): TrackView {
  const track = project.tracks.at(place);
  sure(track !== undefined, `the project has no track at ${place}`);
  return track;
}

export function lastTrack(project: ProjectView): TrackView {
  return trackAt(project, project.tracks.length - 1);
}

type Showing = Pick<CheckRun, "bridge" | "show">;

export async function edited(run: Showing, command: EditCommand): Promise<ProjectView> {
  const { project } = await sendHandStep(run.bridge, commandStep(command));
  run.show(project);
  return project;
}

export async function freshProject(run: Showing): Promise<ProjectView> {
  await run.bridge.leavingForNew(true);
  const made = await run.bridge.newProject(FOUR_FOUR);
  sure(!asksFirst(made), "a new project asked first");
  run.show(made.project);
  return made.project;
}
