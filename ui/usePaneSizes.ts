import { useCallback, useLayoutEffect, useRef, useState, type CSSProperties } from "react";

import type { Bridge, ProjectView } from "./bridge";
import type { PaneDividerProps } from "./PaneDivider";
import { DEFAULT_PANE_SIZES, MIDDLE_LEAST_WIDTH, PANE_LIMITS, withPaneWidth, withinLimits, type Pane, type PaneSizes } from "./paneWidths";

const NOT_RESIZED = "the pane was not resized";

type Pending = Partial<PaneSizes>;

const withoutPane = (pending: Pending, pane: Pane): Pending => Object.fromEntries(Object.entries(pending).filter(([each]) => each !== pane));

const settledAt = (pane: Pane, size: number) => (pending: Pending) => (pending[pane] === size ? withoutPane(pending, pane) : pending);

export const paneSizesStyle = ({ trackList, chat, songMap }: PaneSizes): CSSProperties =>
  ({
    "--track-list-width": `${trackList}px`,
    "--track-list-least": `${PANE_LIMITS.trackList.least}px`,
    "--chat-width": `${chat}px`,
    "--chat-least": `${PANE_LIMITS.chat.least}px`,
    "--middle-least": `${MIDDLE_LEAST_WIDTH}px`,
    "--song-map-height": `${songMap}px`,
  }) as CSSProperties;

const keptOf = (whole: ProjectView | null): PaneSizes => (whole ? { ...whole.paneWidths, songMap: whole.songMapHeight } : DEFAULT_PANE_SIZES);

type SizesBridge = Pick<Bridge, "setPaneWidths" | "setSongMapHeight">;

const sent = (bridge: SizesBridge, { trackList, chat }: PaneSizes, pane: Pane, size: number): Promise<ProjectView> =>
  pane === "songMap" ? bridge.setSongMapHeight(size) : bridge.setPaneWidths(withPaneWidth({ trackList, chat }, pane, size));

export function usePaneSizes(whole: ProjectView | null, bridge: SizesBridge, showSetting: (result: Promise<ProjectView>, refused: string) => Promise<void>) {
  const [pending, setPending] = useState<Pending>({});
  const kept = keptOf(whole);
  const sizes: PaneSizes = { ...kept, ...pending };
  const now = useRef({ kept, sizes });
  useLayoutEffect(() => {
    now.current = { kept, sizes };
  });

  const resize = useCallback(
    (pane: Pane, size: number) => {
      const asked = withinLimits(pane, size);
      if (asked === now.current.kept[pane] && now.current.sizes[pane] === asked) {
        setPending((each) => withoutPane(each, pane));
        return;
      }
      const asking = { ...now.current.sizes, [pane]: asked };
      now.current = { ...now.current, sizes: asking };
      setPending((each) => ({ ...each, [pane]: asked }));
      void showSetting(sent(bridge, asking, pane, asked), NOT_RESIZED).finally(() => setPending(settledAt(pane, asked)));
    },
    [bridge, showSetting],
  );

  const divider = (pane: Pane): PaneDividerProps => ({
    pane,
    size: sizes[pane],
    onDragging: (size) => setPending((each) => (size === null ? withoutPane(each, pane) : { ...each, [pane]: size })),
    onResize: (size) => resize(pane, size),
  });

  return { style: paneSizesStyle(sizes), divider };
}
