import type { CSSProperties } from "react";

import type { TrackId, TrackView } from "./bridge";

export const TRACK_COLOURS = ["blue", "orange", "green", "yellow", "purple", "teal", "red", "pink"] as const;

export type TrackColour = (typeof TRACK_COLOURS)[number];

export const colourWords = (colour: TrackColour) => colour.charAt(0).toUpperCase() + colour.slice(1);

export const colourToken = (colour: TrackColour) => `--track-${colour}`;

export const trackColourStyle = (colour: TrackColour): CSSProperties => ({ "--track-colour": `var(${colourToken(colour)})` }) as CSSProperties;

export const colourOfTheShownTrack = (tracks: readonly TrackView[] | undefined, shown: TrackId | null | undefined) => {
  const colour = tracks?.find((each) => each.id === shown)?.colour;
  return colour && trackColourStyle(colour);
};
