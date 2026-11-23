// The project's tracks, down the left of the editor: which there are, which
// one is showing, and a way to add one.

import type { TrackView } from "./bridge";

export interface TrackListProps {
  tracks: readonly TrackView[];
  /** The id of the track showing in the editor. */
  shown: number | null;
  /** Show this track in the editor. */
  onShow(trackId: number): void;
  /** Add a track. */
  onAdd(): void;
}

export function TrackList({ tracks, shown, onShow, onAdd }: TrackListProps) {
  /** Do it, and give the keyboard back: left on a button, Space would press it again in place of playing. */
  const then = (action: () => void) => (event: React.MouseEvent<HTMLButtonElement>) => {
    event.currentTarget.blur();
    action();
  };
  return (
    <nav className="track-list" aria-label="Tracks">
      {tracks.map((track) => (
        <button
          key={track.id}
          type="button"
          className={track.id === shown ? "track is-shown" : "track"}
          aria-current={track.id === shown ? "true" : undefined}
          title={track.id === shown ? "This track is showing in the editor" : "Show this track in the editor"}
          onClick={then(() => onShow(track.id))}
        >
          {track.name}
        </button>
      ))}
      <button type="button" className="quiet" title="Add a synth track" onClick={then(onAdd)}>
        Add track
      </button>
    </nav>
  );
}
