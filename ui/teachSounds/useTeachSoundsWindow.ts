import { useCallback, useEffect, useState } from "react";

import type { Bridge, ProjectView } from "../bridge";
import { messageOf } from "../errors";
import { TEACHING_NUDGE } from "../beatboxNotices";
import { cleared, said, type Tell } from "../notice";
import {
  afterATake,
  answered,
  askedToClose,
  backInTheWindow,
  opened,
  openedOnTheTake,
  takeLookedAtAgain,
  taughtWhile,
  withNoTakeToShow,
  type TeachSoundsNow,
} from "./teachSoundsState";

export const NOTHING_IN_THE_TAKE_CHANGED = "Nothing in the take changed.";
const TAKE_FIXED = "take fixed";

export interface TeachSoundsShell {
  readonly bridge: Pick<Bridge, "takeFixed">;
  readonly projectsOpened: number;
  readonly showChangeMadeElsewhere: (project: ProjectView) => void;
  readonly tell: Tell;
}

export function useTeachSoundsWindow({ bridge, projectsOpened, showChangeMadeElsewhere, tell }: TeachSoundsShell) {
  const [now, setNow] = useState<TeachSoundsNow>(null);

  useEffect(() => setNow(takeLookedAtAgain), [projectsOpened]);

  const takeTheNudgeAway = () => tell(cleared(TEACHING_NUDGE));

  const applyToTheTake = () => {
    bridge.takeFixed().then(
      (project) => (project === null ? tell(said(TAKE_FIXED, NOTHING_IN_THE_TAKE_CHANGED)) : showChangeMadeElsewhere(project)),
      (why: unknown) => tell(said(TAKE_FIXED, messageOf(why))),
    );
  };

  const answer = (apply: boolean) => {
    if (!now?.asking) return;
    setNow(answered);
    takeTheNudgeAway();
    if (apply) applyToTheTake();
  };

  return {
    now,
    asking: now?.asking ?? false,
    open: useCallback(() => setNow(opened), []),
    openOnTheTake: useCallback(() => setNow(openedOnTheTake), []),
    taught: useCallback((aTakeShows: boolean) => setNow((was) => taughtWhile(was, aTakeShows)), []),
    takeRecorded: useCallback((beatboxed: boolean) => setNow((was) => afterATake(was, { beatboxed })), []),
    noTakeToShow: useCallback(() => setNow(withNoTakeToShow), []),
    close: useCallback(() => setNow(askedToClose), []),
    backToTheWindow: useCallback(() => setNow(backInTheWindow), []),
    apply: () => answer(true),
    dontApply: () => answer(false),
  };
}

export type TeachSounds = ReturnType<typeof useTeachSoundsWindow>;
