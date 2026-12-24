import { KEYS, song, sceneOf } from "../sceneParts";

export const shows = "Settings' Appearance pane, opened from SAW ▸ Settings… over the song: Brightness with Follow My Mac lit, so the page follows the browser's colour scheme, and Colours, the gallery of sixteen colour themes six across with SAW kept. Point at a picture to try it on the page; click one to keep it.";

export const scene = (name: string) => sceneOf(name, song(KEYS), { opening: { type: "settings", pane: "Appearance" } });
