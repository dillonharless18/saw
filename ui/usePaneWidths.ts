import { useCallback, useState, type CSSProperties } from "react";

import type { Bridge, ProjectView } from "./bridge";
import type { PaneDividerProps } from "./PaneDivider";
import { DEFAULT_PANE_WIDTHS, MIDDLE_LEAST_WIDTH, PANE_LIMITS, withPaneWidth, type Pane, type PaneWidths } from "./paneWidths";

const NOT_RESIZED = "the pane was not resized";

interface Dragged {
  pane: Pane;
  width: number;
}

export const paneWidthsStyle = ({ trackList, chat }: PaneWidths): CSSProperties =>
  ({
    "--track-list-width": `${trackList}px`,
    "--track-list-least": `${PANE_LIMITS.trackList.least}px`,
    "--chat-width": `${chat}px`,
    "--chat-least": `${PANE_LIMITS.chat.least}px`,
    "--middle-least": `${MIDDLE_LEAST_WIDTH}px`,
  }) as CSSProperties;

export function usePaneWidths(whole: ProjectView | null, bridge: Pick<Bridge, "setPaneWidths">, showSetting: (result: Promise<ProjectView>, refused: string) => Promise<void>) {
  const [dragged, setDragged] = useState<Dragged | null>(null);
  const kept = whole?.paneWidths ?? DEFAULT_PANE_WIDTHS;
  const widths = dragged === null ? kept : withPaneWidth(kept, dragged.pane, dragged.width);

  const resize = useCallback(
    (pane: Pane, width: number) => {
      void showSetting(bridge.setPaneWidths(withPaneWidth(kept, pane, width)), NOT_RESIZED).finally(() => setDragged(null));
    },
    [bridge, kept, showSetting],
  );

  const divider = (pane: Pane): PaneDividerProps => ({
    pane,
    width: widths[pane],
    onDragging: (width) => setDragged({ pane, width }),
    onResize: (width) => resize(pane, width),
  });

  return { style: paneWidthsStyle(widths), divider };
}
