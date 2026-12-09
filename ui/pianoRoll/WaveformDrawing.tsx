import type { ReactNode } from "react";

import type { ClipView } from "../bridge";
import type { TimeAxis } from "./geometry";
import type { PeaksHeld } from "./usePeaks";
import { waveformColumns, waveformPath } from "./waveform";

const LEVELS_TALL = 256;

export function WaveformFrame({ width, className, children }: { width: number; className: string; children: ReactNode }) {
  return (
    <svg className={className} aria-hidden="true" viewBox={`0 ${-LEVELS_TALL / 2} ${width} ${LEVELS_TALL}`} preserveAspectRatio="none">
      {children}
    </svg>
  );
}

export interface WaveformProps {
  clip: ClipView;
  peaks: PeaksHeld;
  axis: TimeAxis;
  left: number;
}

export function Waveform({ clip, peaks, axis, left }: WaveformProps) {
  const waveform = clip.waveform;
  const held = waveform && peaks.get(waveform.fileKey);
  if (!waveform || !held) return null;
  const d = waveformPath(waveformColumns({ startTick: clip.startTick, endTick: clip.endTick, waveform }, held, axis), left);
  return <path d={d} vectorEffect="non-scaling-stroke" />;
}
