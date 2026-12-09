import type { ClipView } from "../bridge";
import type { Viewport } from "./geometry";
import type { PeaksHeld } from "./usePeaks";
import { Waveform, WaveformFrame } from "./WaveformDrawing";

export interface AudioLaneProps {
  clips: readonly ClipView[];
  peaks: PeaksHeld;
  viewport: Viewport | null;
  gutter: number;
}

export function AudioLane({ clips, peaks, viewport, gutter }: AudioLaneProps) {
  return (
    <div
      role="region"
      aria-label="Audio lane"
      className="audio-lane"
      title="An audio track holds audio, not notes."
      style={{ position: "absolute", inset: 0 }}
    >
      {viewport && (
        <div style={{ position: "absolute", top: 0, bottom: 0, left: gutter, width: viewport.width }}>
          <WaveformFrame width={viewport.width} className="lane-waveform">
            {clips.map((clip) => (
              <Waveform key={clip.id} clip={clip} peaks={peaks} axis={viewport} left={0} />
            ))}
          </WaveformFrame>
        </div>
      )}
    </div>
  );
}
