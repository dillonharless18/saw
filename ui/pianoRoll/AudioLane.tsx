import type { ClipView } from "../bridge";
import { fadeCurve, fadeSpans, hasFades, type FadedClip, type FadeEnd, type FadeSpans } from "./clipFades";
import { tickToX, type Viewport } from "./geometry";
import type { PeaksHeld } from "./usePeaks";
import { Waveform, WaveformFrame } from "./WaveformDrawing";

const LEVELS_HALF = 128;
const HANDLE_SIZE = 10;

export interface AudioLaneProps {
  clips: readonly ClipView[];
  peaks: PeaksHeld;
  viewport: Viewport | null;
  gutter: number;
  tempoBpm: number;
  onPressFade(clip: FadedClip, end: FadeEnd, event: React.MouseEvent<HTMLElement>): void;
}

function curvePath(from: number, to: number, rising: boolean, viewport: Viewport): string {
  return fadeCurve(from, to, rising)
    .map(({ tick, gain }, at) => `${at === 0 ? "M" : "L"}${tickToX(tick, viewport)} ${LEVELS_HALF - 2 * LEVELS_HALF * gain}`)
    .join("");
}

function FadeLines({ spans, viewport }: { spans: FadeSpans; viewport: Viewport }) {
  return (
    <>
      {spans.inEndTick > spans.startTick && <path d={curvePath(spans.startTick, spans.inEndTick, true, viewport)} vectorEffect="non-scaling-stroke" />}
      {spans.soundEndTick > spans.outStartTick && <path d={curvePath(spans.outStartTick, spans.soundEndTick, false, viewport)} vectorEffect="non-scaling-stroke" />}
    </>
  );
}

interface FadeHandlesProps {
  clip: FadedClip;
  spans: FadeSpans;
  viewport: Viewport;
  onPressFade: AudioLaneProps["onPressFade"];
}

function FadeHandle({ clip, end, left, onPressFade }: { clip: FadedClip; end: FadeEnd; left: number; onPressFade: AudioLaneProps["onPressFade"] }) {
  const named = `Fade ${end} of \u201c${clip.name}\u201d`;
  return (
    <span
      className="fade-handle"
      aria-label={named}
      title={end === "in" ? "Drag in to fade it in, back to the corner to take the fade off." : "Drag in to fade it out, back to the corner to take the fade off."}
      style={{ left }}
      onMouseDown={(event) => {
        if (event.button !== 0) return;
        event.preventDefault();
        event.stopPropagation();
        onPressFade(clip, end, event);
      }}
    />
  );
}

function FadeHandles({ clip, spans, viewport, onPressFade }: FadeHandlesProps) {
  return (
    <>
      <FadeHandle clip={clip} end="in" left={tickToX(spans.inEndTick, viewport)} onPressFade={onPressFade} />
      <FadeHandle clip={clip} end="out" left={tickToX(spans.outStartTick, viewport) - HANDLE_SIZE} onPressFade={onPressFade} />
    </>
  );
}

export function AudioLane({ clips, peaks, viewport, gutter, tempoBpm, onPressFade }: AudioLaneProps) {
  const faded = clips.filter(hasFades).map((clip) => ({ clip, spans: fadeSpans(clip, tempoBpm) }));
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
          <WaveformFrame width={viewport.width} className="lane-fade">
            {faded.map(({ clip, spans }) => (
              <FadeLines key={clip.id} spans={spans} viewport={viewport} />
            ))}
          </WaveformFrame>
          {faded.map(({ clip, spans }) => (
            <FadeHandles key={clip.id} clip={clip} spans={spans} viewport={viewport} onPressFade={onPressFade} />
          ))}
        </div>
      )}
    </div>
  );
}
