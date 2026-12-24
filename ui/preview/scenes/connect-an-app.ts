import { KEYS, song, sceneOf } from "../sceneParts";
import type { AiAppsView } from "../../bridge";
import { NO_AI_APPS } from "../../testing/fakeBridge";

const TWO_APPS_ALLOWED: AiAppsView = {
  ...NO_AI_APPS,
  on: true,
  apps: [
    { name: "Claude Desktop", connected: true },
    { name: "Cursor", connected: false },
  ],
};

export const shows = "Settings' AI Apps pane, opened from SAW ▸ Settings… over the song: the switch on, Claude Desktop connected and Cursor allowed.";

export const scene = (name: string) => sceneOf(name, song(KEYS), { opening: { type: "settings", pane: "AI Apps" }, aiApps: TWO_APPS_ALLOWED });
