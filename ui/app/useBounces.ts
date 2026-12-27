import { useCallback, useEffect, useRef } from "react";

import type { Bridge, ProjectView, TrackId } from "../bridge";
import { messageOf } from "../errors";
import type { SetNotice } from "./setNotice";

export interface BouncesShell {
  readonly bridge: Bridge;
  readonly savedFirst: () => Promise<boolean>;
  readonly withFile: (work: () => Promise<void>) => void;
  readonly showChangeMadeElsewhere: (project: ProjectView) => void;
  readonly setNotice: SetNotice;
}

export function useBounces({ bridge, savedFirst, withFile, showChangeMadeElsewhere, setNotice }: BouncesShell) {
  const finishedSoFar = useRef(0);

  useEffect(
    () =>
      bridge.onBounceFinished(({ words, project }) => {
        finishedSoFar.current += 1;
        if (project !== null) showChangeMadeElsewhere(project);
        setNotice(words);
      }),
    [bridge, showChangeMadeElsewhere, setNotice],
  );

  const bounceTrack = useCallback(
    (trackId: TrackId) =>
      withFile(async () => {
        if (!(await savedFirst())) return;
        const finishedBefore = finishedSoFar.current;
        const said = await bridge.bounceTrack(trackId).catch(messageOf);
        if (finishedSoFar.current === finishedBefore) setNotice(said);
      }),
    [bridge, savedFirst, withFile, setNotice],
  );

  return { bounceTrack };
}
