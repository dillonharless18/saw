import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import type { Bridge, EffectControl, ProjectView } from "./bridge";
import type { DrawnEffectSends } from "./DrawnEffectWindow";
import { DRAWN_EFFECT_NOT_CHANGED, drawnWindowTitle, effectIdAt, isDrawnBySaw, type DrawnAt, type Effects } from "./drawnEffects";
import { liveDrag } from "./liveDrag";

export interface DrawnEffectShell {
  bridge: Pick<Bridge, "effectControls" | "dragEffectControl" | "endDrag">;
  whole: ProjectView | null;
  effects: Effects;
  showSetting(result: Promise<ProjectView>, refused: string): Promise<void>;
}

export interface DrawnWindowShown {
  title: string;
  controls: EffectControl[];
}

export interface DrawnEffectWindow {
  shown: DrawnWindowShown | null;
  sends: DrawnEffectSends;
  open(at: DrawnAt): void;
  close(): void;
}

interface Move {
  at: DrawnAt;
  control: number;
  value: number;
}

export function useDrawnEffectWindow({ bridge, whole, effects, showSetting }: DrawnEffectShell): DrawnEffectWindow {
  const [at, setAt] = useState<DrawnAt | null>(null);
  const [controls, setControls] = useState<EffectControl[] | null>(null);
  const stillThere = at !== null && isDrawnBySaw(effects, effectIdAt(whole, at));
  const dragging = useRef(false);

  useEffect(() => {
    if (at !== null && !stillThere) setAt(null);
  }, [at, stillThere]);

  useEffect(() => {
    if (at === null || !stillThere) {
      setControls(null);
      return;
    }
    if (dragging.current) return;
    let current = true;
    bridge.effectControls(at.of, at.place).then(
      (read) => current && setControls(read),
      () => current && setControls(null),
    );
    return () => {
      current = false;
    };
  }, [bridge, at, stillThere, whole]);

  const atNow = useRef(at);
  atNow.current = at;
  const sends = useMemo<DrawnEffectSends>(() => {
    const drag = liveDrag<Move>({
      live: ({ at, control, value }) => showSetting(bridge.dragEffectControl(at.of, at.place, control, value), DRAWN_EFFECT_NOT_CHANGED),
      end: () => showSetting(bridge.endDrag(), DRAWN_EFFECT_NOT_CHANGED),
    });
    const readAgain = (at: DrawnAt) =>
      bridge.effectControls(at.of, at.place).then(
        (read) => atNow.current === at && setControls(read),
        () => undefined,
      );
    return {
      onMove: async (control, value) => {
        const at = atNow.current;
        if (at === null) return;
        const moved = drag.live({ at, control, value });
        if (dragging.current) return moved;
        await drag.end();
        await readAgain(at);
      },
      onDragStart: () => {
        dragging.current = true;
      },
      onDragEnd: () => {
        dragging.current = false;
        void drag.end();
      },
    };
  }, [bridge, showSetting]);

  const shown = at !== null && stillThere && controls !== null ? { title: drawnWindowTitle(whole, effects, at), controls } : null;
  const close = useCallback(() => setAt(null), []);
  return { shown, sends, open: setAt, close };
}
