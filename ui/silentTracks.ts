import type { TrackView } from "./bridge";

export function silentTrackCount(tracks: TrackView[]): number {
  const anySoloed = tracks.some((track) => track.soloed);
  return tracks.filter((track) => track.muted || (anySoloed && !track.soloed)).length;
}

export function silentTracksQuestion(count: number): string {
  return count === 1 ? "1 track is muted. Export it too?" : `${count} tracks are muted. Export them too?`;
}
