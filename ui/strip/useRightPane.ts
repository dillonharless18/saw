import { useState } from "react";

import type { RightPane } from "../chat/rightPane";

interface PaneAsked {
  pane: RightPane;
  inProject: number;
}

export const paneShown = (asked: PaneAsked, projectsOpened: number): RightPane => (asked.inProject === projectsOpened ? asked.pane : "chat");

export function useRightPane(projectsOpened: number): [RightPane, (pane: RightPane) => void] {
  const [asked, setAsked] = useState<PaneAsked>({ pane: "chat", inProject: projectsOpened });
  return [paneShown(asked, projectsOpened), (pane) => setAsked({ pane, inProject: projectsOpened })];
}
