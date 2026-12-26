import { lensPanelScene } from "../sceneParts";

export const shows = "The Lens panel searched for \"triplet\", a word only in the text Claude reads: the lenses whose parts have it, each line showing the part it was found in.";

export const scene = (name: string) => lensPanelScene(name, { type: "find", words: "triplet" });
