import { KEYS, song, sceneOf } from "../sceneParts";

const PATTERNS = ["1", "10", "01", "100", "010", "0100", "2010"];
const SYLLABLES = ["bla", "zor", "min", "ta", "quel", "vor", "shi", "dun"];

const madeUp = (n: number) => SYLLABLES[n % 8] + SYLLABLES[Math.floor(n / 8) % 8] + (n >= 64 ? SYLLABLES[n % 5] : "");

const LONG = Object.fromEntries(Array.from({ length: 120 }, (_, n) => [madeUp(n), PATTERNS[n % PATTERNS.length]]));

export const shows = "Settings' Word Stresses pane with 120 English words kept: only the pane scrolls, between its title and Done.";

export const scene = (name: string) => sceneOf(name, song(KEYS), { opening: { type: "settings", pane: "Word Stresses" }, wordStresses: { en: LONG } });
