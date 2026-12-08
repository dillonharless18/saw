import { isAudioTrack, type ProjectView, type Tick, type TrackId } from "./bridge";
import { trackOf } from "./tracks";

export interface ImportPlace {
  trackId: TrackId | null;
  bar: number;
}

export const importPlace = (whole: ProjectView, shownTrack: TrackId | null, playheadTick: Tick): ImportPlace => {
  const shown = trackOf(whole, shownTrack);
  return {
    trackId: shown && isAudioTrack(shown) ? shown.id : null,
    bar: Math.floor(playheadTick / whole.ticksPerBar) + 1,
  };
};
