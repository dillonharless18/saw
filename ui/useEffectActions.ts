import { useMemo } from "react";
import type { Bridge, HandStep, PluginsView, ProjectView } from "./bridge";
import { messageOf } from "./errors";
import {
  effectAdded,
  effectMoved,
  effectRemoved,
  effectSwitched,
  masterChainOf,
  masterEffectAdded,
  masterEffectMovedLast,
  masterEffectRemoved,
  masterEffectSwitched,
  type EffectChoice,
} from "./effectsMenu";
import type { EffectActions, MasterEffects } from "./TrackEffects";

export const EFFECTS_NOT_CHANGED = "Could not change the effects";

export interface EffectsShell {
  readonly bridge: Bridge;
  readonly whole: ProjectView | null;
  readonly plugins: PluginsView;
  readonly stepOrSay: (step: HandStep, refused: string) => void;
  readonly rescanPlugins: () => void;
  readonly setNotice: (notice: string) => void;
}

export function useEffectActions({ bridge, whole, plugins, stepOrSay, rescanPlugins, setNotice }: EffectsShell) {
  const effectActions = useMemo<EffectActions>(() => {
    const changeEffects = (step: HandStep) => stepOrSay(step, EFFECTS_NOT_CHANGED);
    return {
      onEffect: (track, choice) => whenChosen(choice, rescanPlugins, (id) => changeEffects(effectAdded(track, id))),
      onOpenEffect: (trackId, place) => {
        bridge.openEffectWindow(trackId, place).catch((error) => setNotice(messageOf(error)));
      },
      onRemoveEffect: (track, place) => changeEffects(effectRemoved(track, place)),
      onMoveEffect: (from, place, onto) => changeEffects(effectMoved(from, place, onto)),
      onSwitchEffect: (track, place, on) => changeEffects(effectSwitched(track, place, on)),
    };
  }, [bridge, stepOrSay, rescanPlugins, setNotice]);

  const masterEffectsShown = whole?.masterEffects;
  const masterEffectsOn = whole?.masterEffectsOn;
  const masterEffects = useMemo<MasterEffects>(() => {
    const changeEffects = (step: HandStep) => stepOrSay(step, EFFECTS_NOT_CHANGED);
    const chain = masterChainOf({ masterEffects: masterEffectsShown ?? [], masterEffectsOn: masterEffectsOn ?? [] }, plugins);
    return {
      chain,
      actions: {
        onEffect: (choice) => whenChosen(choice, rescanPlugins, (id) => changeEffects(masterEffectAdded(id))),
        onOpen: (place) => {
          bridge.openMasterEffectWindow(place).catch((error) => setNotice(messageOf(error)));
        },
        onRemove: (place) => changeEffects(masterEffectRemoved(place)),
        onSwitch: (place, on) => changeEffects(masterEffectSwitched(place, on)),
      },
      onMoveLast: (place) => changeEffects(masterEffectMovedLast(place, chain)),
    };
  }, [masterEffectsShown, masterEffectsOn, plugins, bridge, stepOrSay, rescanPlugins, setNotice]);

  return { effectActions, masterEffects };
}

function whenChosen(choice: EffectChoice, rescan: () => void, add: (id: string) => void): void {
  if (choice.kind === "rescan") return rescan();
  if (choice.kind === "effect") add(choice.id);
}
