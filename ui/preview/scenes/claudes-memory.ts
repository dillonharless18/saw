import { KEYS, song, sceneOf, REMEMBERED } from "../sceneParts";

export const shows = "Settings' Claude's Memory pane: When a Project Reopens, and Remember My Preferences on with three preferences remembered, each with Edit and Delete.";

export const scene = (name: string) => sceneOf(name, song(KEYS), { opening: { type: "settings", pane: "Claude's Memory" }, preferences: REMEMBERED });
