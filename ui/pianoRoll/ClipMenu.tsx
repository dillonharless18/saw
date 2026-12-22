import { useRef, useState } from "react";

import type { TrackId } from "../bridge";
import type { TrackChoice } from "./clipToTrack";
import { useClosedByEscapeOrAPressOutside, useFirstItemFocused } from "../menuFocus";

export interface ClipMenuAt {
  x: number;
  y: number;
}

interface ClipMenuProps {
  at: ClipMenuAt;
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
  const menu = useRef<HTMLDivElement>(null);
  const [listingTracks, setListingTracks] = useState<ToTrack | null>(null);
  useClosedByEscapeOrAPressOutside(menu, onClose);
  useFirstItemFocused(menu, listingTracks);
  const style: React.CSSProperties = { position: "fixed", left: at.x, top: at.y };
  if (listingTracks === null) {
    return (
      <div ref={menu} role="menu" aria-label="Clip" className="clip-menu" style={style}>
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
      </div>
    );
  }
  return <TrackList menu={menu} label={listingTracks.label} style={style} tracks={tracks} onChoose={listingTracks.onChoose} onClose={onClose} />;
}

function TrackList({ menu, label, style, tracks, onChoose, onClose }: {
  menu: React.RefObject<HTMLDivElement | null>;
  label: string;
  style: React.CSSProperties;
  tracks: readonly TrackChoice[];
  onChoose(track: TrackId): void;
  onClose(): void;
}) {
  return (
    <div ref={menu} role="menu" aria-label={label} className="clip-menu" style={style}>
      {tracks.map((track) => (
        <button
          key={track.id}
          type="button"
          role="menuitem"
          onClick={() => {
            onClose();
            onChoose(track.id);
          }}
        >
          {track.name}
        </button>
      ))}
    </div>
  );
}
