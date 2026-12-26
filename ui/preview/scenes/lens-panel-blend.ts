import { lensPanelScene } from "../sceneParts";

export const shows = "The Lens panel with Blend… pressed: the blend grid open where the button was, above the lenses.";

export const scene = (name: string) => lensPanelScene(name, { type: "blend" });
