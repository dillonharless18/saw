import { newProject, sceneOf } from "../sceneParts";

export const shows = "A new project: one Synth track, four bars, no notes.";

export const scene = (name: string) => sceneOf(name, newProject);
