import { KEYS, song, sceneOf } from "../sceneParts";

export const shows = "Settings' General pane, as SAW ▸ Settings… opens it: Ask Before Discarding a Proposal and Undo Claude's Mix Changes.";

export const scene = (name: string) => sceneOf(name, song(KEYS), { opening: { type: "settings", pane: "General" } });
