import { useCallback, useLayoutEffect, useRef, useState, type CSSProperties } from "react";

import type { Bridge, ProjectView } from "./bridge";
import type { PaneDividerProps } from "./PaneDivider";
import { DEFAULT_PANE_SIZES, EDITOR_LEAST_HEIGHT, MIDDLE_LEAST_WIDTH, PANE_LIMITS, withPaneWidth, withinLimits, type Pane, type PaneSizes, type SidePane } from "./paneSizes";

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
    "--editor-least": `${EDITOR_LEAST_HEIGHT}px`,
  }) as CSSProperties;

const keptOf = (whole: ProjectView | null): PaneSizes => (whole ? { ...whole.paneWidths, songMap: whole.songMapHeight } : DEFAULT_PANE_SIZES);

type SizesBridge = Pick<Bridge, "setPaneWidths" | "setSongMapHeight">;

type Send = (bridge: SizesBridge, sizes: PaneSizes, size: number) => Promise<ProjectView>;

const sideWidthSent =
  (pane: SidePane): Send =>
  (bridge, { trackList, chat }, size) =>
    bridge.setPaneWidths(withPaneWidth({ trackList, chat }, pane, size));

const SEND: Record<Pane, Send> = {
  trackList: sideWidthSent("trackList"),
  chat: sideWidthSent("chat"),
  songMap: (bridge, _sizes, size) => bridge.setSongMapHeight(size),
};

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
      void showSetting(SEND[pane](bridge, asking, asked), NOT_RESIZED).finally(() => setPending(settledAt(pane, asked)));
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
