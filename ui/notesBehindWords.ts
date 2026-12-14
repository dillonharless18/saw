import type { TrackView } from "./bridge";

export const ON_OTHERS_WORDS = "Show this track’s notes on other tracks";
export const OTHERS_HERE_WORDS = "Show other tracks’ notes here";
export const OVERRULED_NOTE = "No effect while “Show other tracks” is off.";

export type FlipVerb = "Click" | "Choose";

export const onOthersTitle = ({ name, shownOnOthers }: TrackView, verb: FlipVerb) =>
  shownOnOthers
    ? `${name}’s notes are drawn behind the other tracks. ${verb} to keep them to this track.`
    : `${name}’s notes are drawn nowhere but on this track. ${verb} to show them behind the others.`;

export const othersHereTitle = ({ name, showsOthers }: TrackView, verb: FlipVerb) =>
  showsOthers
    ? `The other tracks’ notes are drawn behind ${name}. ${verb} to edit it on its own.`
    : `No other track’s notes are drawn behind ${name}. ${verb} to show them.`;

export const withOverruledNote = (title: string, overruled: boolean) => (overruled ? `${title} (${OVERRULED_NOTE})` : title);
