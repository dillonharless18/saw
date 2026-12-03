import { useMemo, useRef } from "react";

import type { Bridge, EditCommand, ProjectView } from "./bridge";
import { liveDrag } from "./liveDrag";
import type { MasterRowProps } from "./MasterRow";

export const MASTER_NOT_CHANGED = "Could not change the master volume";

interface MasterVolumeSends {
  bridge: Pick<Bridge, "dragSetting" | "endDrag">;
  showSetting(result: Promise<ProjectView>, refused: string): Promise<void>;
  editOrSay(command: EditCommand, refused: string): Promise<boolean>;
}

export function useMasterVolume(volume: number, { bridge, showSetting, editOrSay }: MasterVolumeSends): MasterRowProps {
  const dragging = useRef(false);
  const drag = useMemo(
    () =>
      liveDrag<number>({
        live: (percent) => showSetting(bridge.dragSetting({ type: "masterVolume", percent }), MASTER_NOT_CHANGED),
        end: () => showSetting(bridge.endDrag(), MASTER_NOT_CHANGED),
      }),
    [bridge, showSetting],
  );
  return {
    volume,
    onVolume: async (percent) => {
      if (dragging.current) return drag.live(percent);
      await editOrSay({ type: "setMasterVolume", percent }, MASTER_NOT_CHANGED);
    },
    onDragStart: () => {
      dragging.current = true;
    },
    onDragEnd: () => {
      dragging.current = false;
      void drag.end();
    },
  };
}
