import SINGERS from "../crates/saw-core/src/singers.json";

export interface Singer {
  singer: string;
  exportWords: string;
  pluginNameHas: string;
  steps: string;
  ifTheWordsGoWrong: string;
}

export const KNOWN_SINGERS: readonly Singer[] = SINGERS.singers;

export const singerPlaying = (pluginName: string): Singer | null => {
  const name = pluginName.toLowerCase();
  return KNOWN_SINGERS.find((singer) => name.includes(singer.pluginNameHas)) ?? null;
};

export const exportTrackWords = (pluginName: string): string => {
  return `${singerPlaying(pluginName)?.exportWords ?? SINGERS.plain}…`;
};
