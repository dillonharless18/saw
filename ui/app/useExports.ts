import { useCallback, useState } from "react";

import type { Bridge, TrackExported } from "../bridge";
import { messageOf } from "../errors";
import { silentTrackCount } from "../silentTracks";
import { useExportNotice } from "../useExportNotice";
import { useQuestion } from "../useQuestion";
import type { LatestRef } from "./latest";
import type { SetNotice } from "./setNotice";
import type { FileWork } from "./useFileWork";

const FILE_WORK_UNDER_WAY = "A save, open or export panel is already open in SAW; ask again once the user has closed it.";

export interface ExportsShell {
  readonly bridge: Bridge;
  readonly latest: LatestRef;
  readonly fileWork: FileWork;
  readonly notice: string | null;
  readonly setNotice: SetNotice;
}

export function useExports({ bridge, latest, fileWork, notice, setNotice }: ExportsShell) {
  const { withFile, claimingFileWork } = fileWork;
  const exportNotice = useExportNotice(bridge, setNotice);
  const { answer: includeSilentAnswer, ask: askToIncludeSilent } = useQuestion();
  const [silentCount, setSilentCount] = useState(0);
  const exportToLogic = useCallback(
    () =>
      withFile(async () => {
        const silent = silentTrackCount(latest.current.whole?.tracks ?? []);
        setSilentCount(silent);
        const includeSilent = silent > 0 && (await askToIncludeSilent());
        const newsBefore = exportNotice.starting();
        let exporting: string | null = null;
        try {
          exporting = await bridge.exportToLogic(includeSilent);
        } finally {
          exportNotice.replied(newsBefore, exporting);
        }
      }),
    [askToIncludeSilent, bridge, withFile, exportNotice.starting, exportNotice.replied],
  );

  const exportTrack = useCallback(
    (trackId: number) =>
      withFile(async () => {
        await bridge.exportTrack(trackId);
      }),
    [bridge, withFile],
  );
  const exportTrackForClaude = useCallback(
    (name: string): Promise<TrackExported | null> =>
      claimingFileWork(
        () => Promise.reject(new Error(FILE_WORK_UNDER_WAY)),
        () => bridge.exportTrackNamed(name),
      ),
    [bridge, claimingFileWork],
  );

  const showExportInFinder = useCallback(
    (shown: string) => {
      bridge.showInFinder(shown).catch((error) => setNotice(messageOf(error)));
    },
    [bridge],
  );
  const exportInFinder = exportNotice.finished?.words === notice ? exportNotice.finished.inFinder : null;

  return { exportToLogic, exportTrack, exportTrackForClaude, includeSilentAnswer, silentCount, showExportInFinder, exportInFinder };
}
