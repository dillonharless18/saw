import { lensPanelScene, NARROWEST_CHAT } from "../sceneParts";

export const shows = "The Lens panel at the chat's narrowest, with the saved Jazz-metal lens opened: its parts, what it will change in this song, Start a blend from this, What Claude reads folded, Rename and Delete.";

export const scene = (name: string) => lensPanelScene(name, { type: "open", lens: "Jazz-metal" }, NARROWEST_CHAT);
