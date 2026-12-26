import type { PluginsTold, PluginsView } from "../bridge";

type Knowing =
  | { readonly kind: "known"; readonly project: number }
  | { readonly kind: "asking"; readonly ask: number; readonly toldMeanwhile: PluginsTold | null }
  | { readonly kind: "takingTheNext" };

export interface PluginsHeld {
  readonly view: PluginsView;
  readonly knowing: Knowing;
  readonly forOpened: number | null;
}

export const NOTHING_HELD_YET: PluginsHeld = {
  view: { scanning: true, found: [], effects: [], notRunning: [] },
  knowing: { kind: "takingTheNext" },
  forOpened: null,
};

const knownAs = (view: PluginsTold, forOpened: number | null): PluginsHeld => ({ view, knowing: { kind: "known", project: view.project }, forOpened });

export const asking = (held: PluginsHeld, ask: number, opened: number): PluginsHeld => ({
  ...held,
  knowing: { kind: "asking", ask, toldMeanwhile: null },
  forOpened: opened,
});

export function told(held: PluginsHeld, view: PluginsTold): PluginsHeld {
  const { knowing } = held;
  switch (knowing.kind) {
    case "known":
      return view.project === knowing.project ? { ...held, view } : held;
    case "asking":
      return { ...held, knowing: { ...knowing, toldMeanwhile: view } };
    case "takingTheNext":
      return knownAs(view, held.forOpened);
  }
}

const isTheAsk = (knowing: Knowing, ask: number): knowing is Extract<Knowing, { kind: "asking" }> => knowing.kind === "asking" && knowing.ask === ask;

export function answered(held: PluginsHeld, ask: number, answer: PluginsTold): PluginsHeld {
  if (!isTheAsk(held.knowing, ask)) return held;
  const meanwhile = held.knowing.toldMeanwhile;
  return knownAs(meanwhile?.project === answer.project ? meanwhile : answer, held.forOpened);
}

export function askFailed(held: PluginsHeld, ask: number): PluginsHeld {
  if (!isTheAsk(held.knowing, ask)) return held;
  const meanwhile = held.knowing.toldMeanwhile;
  return meanwhile === null ? { ...held, knowing: { kind: "takingTheNext" } } : knownAs(meanwhile, held.forOpened);
}

const projectShown = (held: PluginsHeld, opened: number): number | null =>
  held.knowing.kind === "known" && held.forOpened === opened ? held.knowing.project : null;

export const shownOf = (held: PluginsHeld, opened: number): PluginsView =>
  projectShown(held, opened) === null ? { ...held.view, notRunning: [] } : held.view;

export const ofTheProjectShown = <Told extends { readonly project: number }>(told: Told | null, held: PluginsHeld, opened: number): Told | null =>
  told !== null && told.project === projectShown(held, opened) ? told : null;
