import { KEYS, song, sceneOf } from "../sceneParts";

export const shows = "Settings' Claude pane, opened from SAW ▸ Settings… over the song: what Claude has cost at the top, then Model, Effort and Cheaper Model for Small Jobs. The pane is longer than the box, so its scroll bar shows; only the pane scrolls, between its title and Done.";

export const scene = (name: string) => sceneOf(name, song(KEYS), { opening: { type: "settings", pane: "Claude" } });
