import { useCallback, useEffect, useRef } from "react";

import type { Bridge, ProjectView, TrackId } from "../bridge";
import { messageOf } from "../errors";
import { said, type Tell } from "../notice";

const BOUNCE = "bounce";

export interface BouncesShell {
  readonly bridge: Bridge;
  readonly savedFirst: () => Promise<boolean>;
  readonly withFile: (work: () => Promise<void>) => void;
  readonly showChangeMadeElsewhere: (project: ProjectView) => void;
  readonly tell: Tell;
}

export function useBounces({ bridge, savedFirst, withFile, showChangeMadeElsewhere, tell }: BouncesShell) {
  const finishedSoFar = useRef(0);

  useEffect(
    () =>
      bridge.onBounceFinished(({ words, project }) => {
        finishedSoFar.current += 1;
        if (project !== null) showChangeMadeElsewhere(project);
        tell(said(BOUNCE, words));
      }),
    [bridge, showChangeMadeElsewhere, tell],
  );

  const bounceTrack = useCallback(
    (trackId: TrackId) =>
      withFile(async () => {
        if (!(await savedFirst())) return;
        const finishedBefore = finishedSoFar.current;
        const told = await bridge.bounceTrack(trackId).catch(messageOf);
        if (finishedSoFar.current === finishedBefore) tell(said(BOUNCE, told));
      }),
    [bridge, savedFirst, withFile, tell],
  );

  return { bounceTrack };
}
