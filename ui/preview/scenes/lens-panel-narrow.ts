import { lensPanelScene, NARROWEST_CHAT } from "../sceneParts";

export const shows = "The Lens panel at the chat's narrowest, searched for \"triplet\": each line found by a part shows that part.";

export const scene = (name: string) => lensPanelScene(name, { type: "find", words: "triplet" }, NARROWEST_CHAT);
