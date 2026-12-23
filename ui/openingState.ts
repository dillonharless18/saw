import { openingWords, windowTitle } from "./appView";
import type { ProjectOpening } from "./bridge";

export type OpeningState =
  | { readonly kind: "idle" }
  | { readonly kind: "launching" }
  | { readonly kind: "choosing" }
  | { readonly kind: "opening"; readonly opening: ProjectOpening; readonly longWhile: boolean };

export type OpeningEvent =
  | { readonly type: "began" }
  | { readonly type: "told"; readonly opening: ProjectOpening }
  | { readonly type: "aWhile" }
  | { readonly type: "ended" };

export interface PluginsStarted {
  readonly started: number;
  readonly of: number;
}

export type WindowShows =
  | { readonly kind: "project" }
  | { readonly kind: "blank" }
  | { readonly kind: "loading"; readonly name: string; readonly words: string; readonly progress: PluginsStarted | null };

export const NOTHING_OPENING: OpeningState = { kind: "idle" };
export const AT_LAUNCH: OpeningState = { kind: "launching" };

export function openingAfter(state: OpeningState, event: OpeningEvent): OpeningState {
  switch (event.type) {
    case "began":
      return state.kind === "idle" ? { kind: "choosing" } : state;
    case "told":
      return state.kind === "idle" ? state : { kind: "opening", opening: event.opening, longWhile: false };
    case "aWhile":
      return state.kind === "opening" ? { ...state, longWhile: true } : state;
    case "ended":
      return NOTHING_OPENING;
  }
}

export function openingScreen(state: OpeningState): WindowShows {
  switch (state.kind) {
    case "idle":
    case "choosing":
      return { kind: "project" };
    case "launching":
      return { kind: "blank" };
    case "opening": {
      const { name, started, of } = state.opening;
      return { kind: "loading", name, words: openingWords(state.opening, state.longWhile), progress: of === 0 ? null : { started, of } };
    }
  }
}

export const coversTheProject = (screen: WindowShows) => screen.kind !== "project";

export const leavePromptNames = (screen: WindowShows, name: string) => (screen.kind === "loading" ? screen.name : name);

export const titleShown = (screen: WindowShows, name: string, unsaved: boolean) => (screen.kind === "loading" ? screen.name : windowTitle(name, unsaved));
