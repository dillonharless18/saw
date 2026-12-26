import { KEYS, song, sceneOf } from "../sceneParts";

const KEPT = {
  en: { glimmerous: "100", gonna: "10", outta: "10", shoobie: "10", yeah: "1" },
  es: { vamo: "10", pa: "1" },
};

export const shows = "Settings' Word Stresses pane with a few words kept: English and Spanish lists, each word's stress in plain words with Change and Remove, a row to add a word, and Clear … List….";

export const scene = (name: string) => sceneOf(name, song(KEYS), { opening: { type: "settings", pane: "Word Stresses" }, wordStresses: KEPT });
