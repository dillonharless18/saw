import type { RefObject } from "react";

import type { KeyboardName, ProjectView, TrackId } from "../bridge";
import type { OnScreen } from "../editorAsked";

export interface Latest {
  whole: ProjectView | null;
  shownTrack: TrackId | null;
  selectedTracks: readonly TrackId[];
  onDrumTrack: boolean;
  keyboards: KeyboardName[] | null;
  onScreen: OnScreen;
}

export type LatestRef = RefObject<Latest>;
