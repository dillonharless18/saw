import { KEYS, song, sceneOf } from "../sceneParts";

export const shows = "Settings' Word Stresses pane before Claude has answered any word: both lists say Nothing yet, each with a row to add a word.";

export const scene = (name: string) => sceneOf(name, song(KEYS), { opening: { type: "settings", pane: "Word Stresses" } });
