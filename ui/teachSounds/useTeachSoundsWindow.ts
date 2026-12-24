import { useCallback, useEffect, useState } from "react";

import type { SetNotice } from "../app/setNotice";
import type { Bridge, ProjectView } from "../bridge";
import { messageOf } from "../errors";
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

export interface TeachSoundsShell {
  readonly bridge: Pick<Bridge, "takeFixed">;
  readonly teachingNudge: string | null;
  readonly projectsOpened: number;
  readonly setTeachingNudge: (nudge: string | null) => void;
  readonly showChangeMadeElsewhere: (project: ProjectView) => void;
  readonly setNotice: SetNotice;
}

export function useTeachSoundsWindow({ bridge, teachingNudge, projectsOpened, setTeachingNudge, showChangeMadeElsewhere, setNotice }: TeachSoundsShell) {
  const [now, setNow] = useState<TeachSoundsNow>(null);

  useEffect(() => setNow(takeLookedAtAgain), [projectsOpened]);

  const takeTheNudgeAway = () => {
    setTeachingNudge(null);
    setNotice((told) => (told === teachingNudge ? null : told));
  };

  const applyToTheTake = () => {
    bridge.takeFixed().then(
      (project) => (project === null ? setNotice(NOTHING_IN_THE_TAKE_CHANGED) : showChangeMadeElsewhere(project)),
      (why: unknown) => setNotice(messageOf(why)),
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
