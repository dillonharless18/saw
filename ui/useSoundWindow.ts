import { useEffect, useMemo, useState } from "react";

import type { EditCommand, ProjectView, TrackId } from "./bridge";
import { soundWindowOf, type SoundWindowShown } from "./soundSettings";
import { soundSettingsSends, type SoundSettingsSends } from "./soundSettingsSends";
import type { LiveSlider } from "./useLiveSlider";

export interface SoundWindow {
  shown: SoundWindowShown | null;
  sends: SoundSettingsSends;
  open(trackId: TrackId): void;
  close(): void;
}

export function useSoundWindow(
  whole: ProjectView | null,
  slider: LiveSlider,
  editOrSay: (command: EditCommand, refused: string) => Promise<unknown>,
): SoundWindow {
  const [trackId, setTrackId] = useState<TrackId | null>(null);
  const shown = soundWindowOf(whole, trackId);
  const sends = useMemo(() => soundSettingsSends(slider, editOrSay), [slider, editOrSay]);
  const trackCannotShowIt = trackId !== null && shown === null;
  useEffect(() => {
    if (trackCannotShowIt) setTrackId(null);
  }, [trackCannotShowIt]);
  return { shown, sends, open: setTrackId, close: () => setTrackId(null) };
}
