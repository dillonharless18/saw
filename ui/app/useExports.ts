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
  const { starting, replied } = exportNotice;
  const noticing = useCallback(
    async (exportNow: () => Promise<string | null>) => {
      const newsBefore = starting();
      let exporting: string | null = null;
      try {
        exporting = await exportNow();
      } finally {
        replied(newsBefore, exporting);
      }
    },
    [starting, replied],
  );
  const exportToLogic = useCallback(
    () =>
      withFile(async () => {
        const silent = silentTrackCount(latest.current.whole?.tracks ?? []);
        setSilentCount(silent);
        const includeSilent = silent > 0 && (await askToIncludeSilent());
        await noticing(() => bridge.exportToLogic(includeSilent));
      }),
    [askToIncludeSilent, bridge, withFile, noticing],
  );
  const exportSongWav = useCallback(() => withFile(() => noticing(() => bridge.exportSongWav())), [bridge, withFile, noticing]);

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

  return { exportToLogic, exportSongWav, exportTrack, exportTrackForClaude, includeSilentAnswer, silentCount, showExportInFinder, exportInFinder };
}
