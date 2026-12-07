import { useMemo, useRef } from "react";

import type { Bridge, EditCommand, LiveSetting, ProjectView } from "./bridge";
import { liveDrag } from "./liveDrag";

export interface LiveSliderSends {
  bridge: Pick<Bridge, "dragSetting" | "endDrag">;
  showSetting(result: Promise<ProjectView>, refused: string): Promise<void>;
  editOrSay(command: EditCommand, refused: string): Promise<boolean>;
}

export interface SliderMove {
  live: LiveSetting;
  step: EditCommand;
  refused: string;
}

export interface LiveSlider {
  move(to: SliderMove): Promise<void>;
  onDragStart(): void;
  onDragEnd(): void;
}

export function useLiveSlider({ bridge, showSetting, editOrSay }: LiveSliderSends): LiveSlider {
  const dragging = useRef(false);
  const refusedLast = useRef("");
  const drag = useMemo(
    () =>
      liveDrag<SliderMove>({
        live: ({ live, refused }) => showSetting(bridge.dragSetting(live), refused),
        end: () => showSetting(bridge.endDrag(), refusedLast.current),
      }),
    [bridge, showSetting],
  );
  return useMemo(
    () => ({
      move: async (to) => {
        refusedLast.current = to.refused;
        if (dragging.current) return drag.live(to);
        await editOrSay(to.step, to.refused);
      },
      onDragStart: () => {
        dragging.current = true;
      },
      onDragEnd: () => {
        dragging.current = false;
        void drag.end();
      },
    }),
    [drag, editOrSay],
  );
}
