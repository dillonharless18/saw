import { useState } from "react";

import type { TrackId } from "../bridge";
import { MenuPanel } from "../MenuPanel";
import type { MenuAt } from "../useKeptOnScreen";
import type { TrackChoice } from "./clipToTrack";

interface ClipMenuProps {
  at: MenuAt;
  tracks: readonly TrackChoice[];
  noTrack: string;
  onMoveToTrack(track: TrackId): void;
  onCopyToTrack(track: TrackId): void;
  noFades: string | null;
  onFades(): void;
  onClose(): void;
}

interface ToTrack {
  label: string;
  onChoose(track: TrackId): void;
}

function ToTrackItem({ toTrack, tracks, noTrack, onList }: { toTrack: ToTrack; tracks: readonly TrackChoice[]; noTrack: string; onList(toTrack: ToTrack): void }) {
  return (
    <button
      type="button"
      role="menuitem"
      disabled={tracks.length === 0}
      title={tracks.length === 0 ? noTrack : undefined}
      onClick={() => onList(toTrack)}
    >
      {toTrack.label}…
    </button>
  );
}

export function ClipMenu({ at, tracks, noTrack, onMoveToTrack, onCopyToTrack, noFades, onFades, onClose }: ClipMenuProps) {
  const [listingTracks, setListingTracks] = useState<ToTrack | null>(null);
  if (listingTracks === null) {
    return (
      <MenuPanel key="Clip" label="Clip" at={at} className="clip-menu" onClose={onClose}>
        <ToTrackItem toTrack={{ label: "Move to track", onChoose: onMoveToTrack }} tracks={tracks} noTrack={noTrack} onList={setListingTracks} />
        <ToTrackItem toTrack={{ label: "Copy to track", onChoose: onCopyToTrack }} tracks={tracks} noTrack={noTrack} onList={setListingTracks} />
        <button
          type="button"
          role="menuitem"
          disabled={noFades !== null}
          title={noFades ?? undefined}
          onClick={() => {
            onClose();
            onFades();
          }}
        >
          Fades…
        </button>
      </MenuPanel>
    );
  }
  return (
    <MenuPanel key={listingTracks.label} label={listingTracks.label} at={at} className="clip-menu" onClose={onClose}>
      {tracks.map((track) => (
        <button
          key={track.id}
          type="button"
          role="menuitem"
          onClick={() => {
            onClose();
            listingTracks.onChoose(track.id);
          }}
        >
          {track.name}
        </button>
      ))}
    </MenuPanel>
  );
}
