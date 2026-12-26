import { lensPanelScene } from "../sceneParts";

export const shows = "The Lens panel with Jazz in use and the Jazz lens opened in place: its parts' plain lines, what it will change in this song, and What Claude reads folded.";

export const scene = (name: string) => lensPanelScene(name, { type: "open", lens: "Jazz" });
