import { useMemo, useRef } from "react";
import type { Bridge, HandStep, PluginsView, ProjectView } from "./bridge";
import { effectIdAt, isDrawnBySaw, type DrawnAt } from "./drawnEffects";
import { messageOf } from "./errors";
import { said, type Tell } from "./notice";
import { MASTER_STRIP, effectAdded, effectMovedLast, effectRemoved, effectSwitched, masterChainOf, type EffectChoice } from "./effectsMenu";
import { chainActionsOf, type EffectActions, type MoveEffect, type StripEffects } from "./TrackEffects";

const EFFECTS_NOT_CHANGED = "Could not change the effects";
const EFFECT_WINDOW = "effect window";
const EFFECT_RESTART = "effect restart";

export interface EffectsShell {
  readonly bridge: Bridge;
  readonly whole: ProjectView | null;
  readonly plugins: PluginsView;
  readonly stepOrSay: (step: HandStep, refused: string) => void;
  readonly rescanPlugins: () => void;
  readonly tell: Tell;
  readonly openDrawn: (at: DrawnAt) => void;
}

export function useEffectActions({ bridge, whole, plugins, stepOrSay, rescanPlugins, tell, openDrawn }: EffectsShell) {
  const wholeNow = useRef(whole);
  wholeNow.current = whole;
  const effectsNow = useRef(plugins.effects);
  effectsNow.current = plugins.effects;
  const { effectActions, moveEffect } = useMemo(() => {
    const changeEffects = (step: HandStep) => stepOrSay(step, EFFECTS_NOT_CHANGED);
    const effectActions: EffectActions = {
      onEffect: (of, choice) => whenChosen(choice, rescanPlugins, (id) => changeEffects(effectAdded(of, id))),
      onOpen: (of, place) => {
        if (isDrawnBySaw(effectsNow.current, effectIdAt(wholeNow.current, { of, place }))) return openDrawn({ of, place });
        bridge.openEffectWindow(of, place).catch((error) => tell(said(EFFECT_WINDOW, messageOf(error))));
      },
      onRemove: (of, place) => changeEffects(effectRemoved(of, place)),
      onSwitch: (of, place, on) => changeEffects(effectSwitched(of, place, on)),
      onRestart: (of) => {
        bridge.restartPlugin(of).catch((error) => tell(said(EFFECT_RESTART, messageOf(error))));
      },
    };
    const moveEffect: MoveEffect = (from, place, onto, effectsOnto) => changeEffects(effectMovedLast(from, place, onto, effectsOnto));
    return { effectActions, moveEffect };
  }, [bridge, stepOrSay, rescanPlugins, tell, openDrawn]);

  const masterEffectsShown = whole?.masterEffects;
  const masterEffectsOn = whole?.masterEffectsOn;
  const masterEffectSlots = whole?.masterEffectSlots;
  const masterEffects = useMemo<StripEffects>(
    () => ({
      chain: masterChainOf({ masterEffects: masterEffectsShown ?? [], masterEffectsOn: masterEffectsOn ?? [], masterEffectSlots: masterEffectSlots ?? [] }, plugins),
      actions: chainActionsOf(MASTER_STRIP, effectActions),
    }),
    [masterEffectsShown, masterEffectsOn, masterEffectSlots, plugins, effectActions],
  );

  return { effectActions, masterEffects, moveEffect };
}

function whenChosen(choice: EffectChoice, rescan: () => void, add: (id: string) => void): void {
  if (choice.kind === "rescan") return rescan();
  if (choice.kind === "effect") add(choice.id);
}
