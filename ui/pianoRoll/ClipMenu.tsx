import { useEffect, useRef, useState } from "react";

import type { TrackId } from "../bridge";
import type { TrackChoice } from "./clipToTrack";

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
  onClose(): void;
}

interface ToTrack {
  label: string;
  onChoose(track: TrackId): void;
}

function useClosedByEscapeOrAPressOutside(menu: React.RefObject<HTMLElement | null>, onClose: () => void) {
  const latestClose = useRef(onClose);
  latestClose.current = onClose;
  useEffect(() => {
    function onKey(event: KeyboardEvent) {
      if (event.key !== "Escape") return;
      event.stopPropagation();
      latestClose.current();
    }
    function onPress(event: MouseEvent) {
      if (event.target instanceof Node && menu.current?.contains(event.target)) return;
      latestClose.current();
    }
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("mousedown", onPress, true);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("mousedown", onPress, true);
    };
  }, [menu]);
}

function useFirstItemFocused(menu: React.RefObject<HTMLElement | null>, showing: unknown) {
  useEffect(() => {
    menu.current?.querySelector<HTMLElement>("[role=menuitem]:not([disabled])")?.focus();
  }, [menu, showing]);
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

export function ClipMenu({ at, tracks, noTrack, onMoveToTrack, onCopyToTrack, onClose }: ClipMenuProps) {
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
