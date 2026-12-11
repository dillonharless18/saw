import { useEffect, useMemo, useState } from "react";

import { NO_LIVE_NOTES, type Bridge, type LiveNoteView, type LiveNotesView, type TrackId } from "./bridge";

type LiveNotesBridge = Pick<Bridge, "onLiveNotes">;

export const NONE_LIVE: readonly LiveNoteView[] = [];

export const liveOn = (live: LiveNotesView, trackId: TrackId | null): readonly LiveNoteView[] =>
  trackId !== null && live.trackId === trackId ? live.notes : NONE_LIVE;

export function useLiveNotesOn(bridge: LiveNotesBridge, trackId: TrackId | null): readonly LiveNoteView[] {
  const [live, setLive] = useState<LiveNotesView>(NO_LIVE_NOTES);
  useEffect(() => bridge.onLiveNotes(setLive), [bridge]);
  return useMemo(() => liveOn(live, trackId), [live, trackId]);
}
