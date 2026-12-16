import { useCallback, useMemo, useState } from "react";

import type { ProjectView, TrackId } from "../bridge";
import { afterClick, namesOfTracks, NO_TRACKS_CHOSEN, selectedTracks, type SelectHow, type TrackSelection } from "../trackSelection";

export interface TrackSelectionShell {
  readonly whole: ProjectView | null;
  readonly shownTrack: TrackId | null;
  readonly projectsOpened: number;
  readonly show: (trackId: TrackId) => void;
}

export type PickTrack = (trackId: TrackId, how: SelectHow) => void;

export interface TrackSelectionHands {
  readonly selected: readonly TrackId[];
  readonly names: readonly string[];
  readonly pick: PickTrack;
}

interface ChosenInProject {
  readonly opened: number;
  readonly selection: TrackSelection;
}

export function useTrackSelection({ whole, shownTrack, projectsOpened, show }: TrackSelectionShell): TrackSelectionHands {
  const [kept, setKept] = useState<ChosenInProject>({ opened: projectsOpened, selection: NO_TRACKS_CHOSEN });
  const selection = kept.opened === projectsOpened ? kept.selection : NO_TRACKS_CHOSEN;
  const tracks = whole?.tracks;
  const order = useMemo(() => tracks?.map((track) => track.id) ?? [], [tracks]);
  const selected = useMemo(() => selectedTracks(selection, order, shownTrack), [selection, order, shownTrack]);
  const names = useMemo(() => namesOfTracks(tracks ?? [], selected), [tracks, selected]);
  const pick = useCallback<PickTrack>(
    (trackId, how) => {
      const after = afterClick(selection, order, shownTrack, trackId, how);
      setKept({ opened: projectsOpened, selection: after.selection });
      show(after.show);
    },
    [selection, order, shownTrack, projectsOpened, show],
  );
  return { selected, names, pick };
}
