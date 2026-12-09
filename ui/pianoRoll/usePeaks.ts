import { useEffect, useRef, useState } from "react";

import type { AudioFileKey, ClipView, PeaksView } from "../bridge";

export type PeaksOf = (file: AudioFileKey) => Promise<PeaksView | null>;

export type PeaksHeld = ReadonlyMap<AudioFileKey, PeaksView>;

const FILE_KEYS_APART = " ";

const filesOf = (clips: readonly ClipView[]): string =>
  [...new Set(clips.flatMap((clip) => (clip.waveform ? [clip.waveform.fileKey] : [])))].join(FILE_KEYS_APART);

const filesIn = (files: string): AudioFileKey[] => (files === "" ? [] : files.split(FILE_KEYS_APART).map(Number));

export function usePeaks(clips: readonly ClipView[], peaksOf: PeaksOf): PeaksHeld {
  const [held, setHeld] = useState<PeaksHeld>(() => new Map());
  const asked = useRef(new Set<AudioFileKey>());
  const files = filesOf(clips);

  useEffect(() => {
    for (const file of filesIn(files).filter((each) => !asked.current.has(each))) {
      asked.current.add(file);
      peaksOf(file)
        .then((peaks) => (peaks ? setHeld((before) => new Map(before).set(file, peaks)) : asked.current.delete(file)))
        .catch((error) => console.error("could not read an audio file's peaks:", error));
    }
  }, [files, peaksOf]);

  return held;
}
