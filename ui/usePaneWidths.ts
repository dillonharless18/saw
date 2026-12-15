import { useCallback, useLayoutEffect, useRef, useState, type CSSProperties } from "react";

import type { Bridge, ProjectView } from "./bridge";
import type { PaneDividerProps } from "./PaneDivider";
import { DEFAULT_PANE_WIDTHS, MIDDLE_LEAST_WIDTH, PANE_LIMITS, withPaneWidth, withinLimits, type Pane, type PaneWidths } from "./paneWidths";

const NOT_RESIZED = "the pane was not resized";

type Pending = Partial<PaneWidths>;

const withoutPane = (pending: Pending, pane: Pane): Pending => Object.fromEntries(Object.entries(pending).filter(([each]) => each !== pane));

const settledAt = (pane: Pane, width: number) => (pending: Pending) => (pending[pane] === width ? withoutPane(pending, pane) : pending);

export const paneWidthsStyle = ({ trackList, chat }: PaneWidths): CSSProperties =>
  ({
    "--track-list-width": `${trackList}px`,
    "--track-list-least": `${PANE_LIMITS.trackList.least}px`,
    "--chat-width": `${chat}px`,
    "--chat-least": `${PANE_LIMITS.chat.least}px`,
    "--middle-least": `${MIDDLE_LEAST_WIDTH}px`,
  }) as CSSProperties;

export function usePaneWidths(whole: ProjectView | null, bridge: Pick<Bridge, "setPaneWidths">, showSetting: (result: Promise<ProjectView>, refused: string) => Promise<void>) {
  const [pending, setPending] = useState<Pending>({});
  const kept = whole?.paneWidths ?? DEFAULT_PANE_WIDTHS;
  const widths: PaneWidths = { ...kept, ...pending };
  const now = useRef({ kept, widths });
  useLayoutEffect(() => {
    now.current = { kept, widths };
  });

  const resize = useCallback(
    (pane: Pane, width: number) => {
      const asked = withinLimits(pane, width);
      if (asked === now.current.kept[pane] && now.current.widths[pane] === asked) {
        setPending((each) => withoutPane(each, pane));
        return;
      }
      const sent = withPaneWidth(now.current.widths, pane, asked);
      now.current = { ...now.current, widths: sent };
      setPending((each) => ({ ...each, [pane]: asked }));
      void showSetting(bridge.setPaneWidths(sent), NOT_RESIZED).finally(() => setPending(settledAt(pane, asked)));
    },
    [bridge, showSetting],
  );

  const divider = (pane: Pane): PaneDividerProps => ({
    pane,
    width: widths[pane],
    onDragging: (width) => setPending((each) => (width === null ? withoutPane(each, pane) : { ...each, [pane]: width })),
    onResize: (width) => resize(pane, width),
  });

  return { style: paneWidthsStyle(widths), divider };
}
