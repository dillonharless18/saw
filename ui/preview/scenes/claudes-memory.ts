import { KEYS, song, sceneOf } from "../sceneParts";
import type { Preference } from "../../bridge";

const REMEMBERED: Preference[] = [
  { text: "Likes swung drums", added: "2026-12-02" },
  { text: "Keeps the bass simple under a busy melody", added: "2026-12-09" },
  { text: "Writes in minor keys more often than major", added: "2026-12-14" },
];

export const shows = "Settings' Claude's Memory pane: When a Project Reopens, and Remember My Preferences on with three preferences remembered, each with Edit and Delete.";

export const scene = (name: string) => sceneOf(name, song(KEYS), { opening: { type: "settings", pane: "Claude's Memory" }, preferences: REMEMBERED });
