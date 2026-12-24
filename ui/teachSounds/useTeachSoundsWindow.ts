import { useState } from "react";

import type { SetNotice } from "../app/setNotice";
import type { Bridge, ProjectView } from "../bridge";
import { messageOf } from "../errors";
import { answered, askedToClose, backInTheWindow, opened, openedOnTheTake, taughtOnTheTake, type TeachSoundsWindowNow } from "./teachSoundsState";

export interface TeachSoundsShell {
  readonly bridge: Pick<Bridge, "takeFixed">;
  readonly teachingNudge: string | null;
  readonly setTeachingNudge: (nudge: string | null) => void;
  readonly showChangeMadeElsewhere: (project: ProjectView) => void;
  readonly setNotice: SetNotice;
}

export function useTeachSoundsWindow({ bridge, teachingNudge, setTeachingNudge, showChangeMadeElsewhere, setNotice }: TeachSoundsShell) {
  const [now, setNow] = useState<TeachSoundsWindowNow>(null);

  const takeTheNudgeAway = () => {
    setTeachingNudge(null);
    setNotice((told) => (told === teachingNudge ? null : told));
  };

  const applyToTheTake = () => {
    bridge.takeFixed().then(
      (project) => {
        if (project !== null) showChangeMadeElsewhere(project);
      },
      (why: unknown) => setNotice(messageOf(why)),
    );
  };

  const answer = (apply: boolean) => {
    setNow(answered);
    takeTheNudgeAway();
    if (apply) applyToTheTake();
  };

  return {
    now,
    asking: now?.asking ?? false,
    open: () => setNow(opened),
    openOnTheTake: () => setNow(openedOnTheTake),
    taughtOnTheTake: () => setNow(taughtOnTheTake),
    close: () => setNow(askedToClose),
    backToTheWindow: () => setNow(backInTheWindow),
    apply: () => answer(true),
    dontApply: () => answer(false),
  };
}

export type TeachSounds = ReturnType<typeof useTeachSoundsWindow>;
