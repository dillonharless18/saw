import type { Dispatch, RefObject, SetStateAction } from "react";

import type { KeyboardName, ProjectView, TrackId } from "../bridge";
import type { OnScreen } from "../editorAsked";
import type { useEditResults } from "./useEditResults";

export interface Latest {
  whole: ProjectView | null;
  shownTrack: TrackId | null;
  onDrumTrack: boolean;
  keyboards: KeyboardName[] | null;
  onScreen: OnScreen;
}

export type LatestRef = RefObject<Latest>;

export type SetNotice = Dispatch<SetStateAction<string | null>>;

export type EditResults = ReturnType<typeof useEditResults>;
