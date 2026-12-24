import { KEYS, song, sceneOf, TWO_APPS_ALLOWED } from "../sceneParts";

export const shows = "Settings' AI Apps pane, opened from SAW ▸ Settings… over the song: the switch on, Claude Desktop connected and Cursor allowed.";

export const scene = (name: string) => sceneOf(name, song(KEYS), { opening: { type: "settings", pane: "AI Apps" }, aiApps: TWO_APPS_ALLOWED });
