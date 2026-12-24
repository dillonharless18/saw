import type { ShownTheme } from "../settings/theme";
import { colourToken, TRACK_COLOURS, type TrackColour } from "../trackColours";

export type Side = ShownTheme;
export const SIDES: readonly Side[] = ["dark", "light"];

export type TrackToken = `--track-${TrackColour}`;
export const trackToken = (colour: TrackColour) => colourToken(colour) as TrackToken;
export const TRACK_TOKENS: readonly TrackToken[] = TRACK_COLOURS.map(trackToken);
export const SOUND_TOKENS = ["--sound-0", "--sound-1", "--sound-2", "--sound-3", "--sound-4", "--sound-5", "--sound-6", "--sound-7", "--sound-8", "--sound-9"] as const;

export const SOLID_TOKENS = [
  "--bg",
  "--surface",
  "--surface-raised",
  "--border",
  "--divider",
  "--text",
  "--text-muted",
  "--switch-off-border",
  "--accent",
  "--accent-text",
  "--accent-as-words",
  "--bus",
  "--grid-line",
  "--grid-bar-line",
  "--key-white",
  "--key-black",
  "--keyboard-white",
  "--keyboard-black",
  "--note",
  "--note-selected",
  "--note-proposed",
  "--lyric-dark",
  "--lyric-light",
  "--note-proposed-lyric",
  "--check-mark",
  "--card-accepted",
  "--card-set-aside",
  "--card-discarded",
  "--playhead",
  "--recording",
  "--meter",
  "--meter-clipped",
  "--scale-marker",
  ...SOUND_TOKENS,
  ...TRACK_TOKENS,
  "--kit-skin",
  "--kit-shell",
] as const;

export const SEE_THROUGH_TOKENS = ["--note-ghost", "--cycle-region", "--cycle-region-off", "--cycle-bar-off", "--scale-root-line", "--clip-gap"] as const;

export type SolidToken = (typeof SOLID_TOKENS)[number];
export type SeeThroughToken = (typeof SEE_THROUGH_TOKENS)[number];
export type ColourToken = SolidToken | SeeThroughToken;

export const COLOUR_TOKENS: readonly ColourToken[] = [...SOLID_TOKENS, ...SEE_THROUGH_TOKENS];

export type ColourTokens = Record<ColourToken, string>;

export const SAME_IN_EVERY_THEME = ["--note-behind", "--outside-proposal", "--kit-brass", "--kit-brass-edge", "--kit-brass-groove", "--kit-ink", "--kit-brass-ink"] as const;
