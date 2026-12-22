import type { ClipView } from "../bridge";
import { fadeCurve, fadeSpans, canFade, type FadedClip, type FadeEnd, type FadeSpans } from "./clipFades";
import { crossfadedEdges, crossfadeSpan, hasJoin, type CrossfadeSpan, type JoinedClip } from "./clipCrossfades";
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
  onPressCrossfade(clip: JoinedClip, event: React.MouseEvent<HTMLElement>): void;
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

function CrossingLines({ span, viewport }: { span: CrossfadeSpan; viewport: Viewport }) {
  if (span.endTick <= span.startTick) return null;
  return (
    <>
      <path d={curvePath(span.startTick, span.endTick, false, viewport)} vectorEffect="non-scaling-stroke" />
      <path d={curvePath(span.startTick, span.endTick, true, viewport)} vectorEffect="non-scaling-stroke" />
    </>
  );
}

function CrossfadeHandle({ clip, span, viewport, onPressCrossfade }: { clip: JoinedClip; span: CrossfadeSpan; viewport: Viewport; onPressCrossfade: AudioLaneProps["onPressCrossfade"] }) {
  const { refused } = clip.crossfade;
  return (
    <span
      className={refused ? "crossfade-handle refused" : "crossfade-handle"}
      aria-label={`Crossfade of \u201c${clip.name}\u201d into the next clip`}
      aria-disabled={refused !== null || undefined}
      title={refused ? `No crossfade here: ${refused}.` : "Drag out from the join to crossfade into the next clip, back to the join to take it off."}
      style={{ left: tickToX(span.endTick, viewport) - HANDLE_SIZE / 2 }}
      onMouseDown={(event) => {
        if (event.button !== 0) return;
        event.preventDefault();
        event.stopPropagation();
        if (!refused) onPressCrossfade(clip, event);
      }}
    />
  );
}

interface FadeHandlesProps {
  clip: FadedClip;
  spans: FadeSpans;
  viewport: Viewport;
  shown: Record<FadeEnd, boolean>;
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

function FadeHandles({ clip, spans, viewport, shown, onPressFade }: FadeHandlesProps) {
  return (
    <>
      {shown.in && <FadeHandle clip={clip} end="in" left={tickToX(spans.inEndTick, viewport)} onPressFade={onPressFade} />}
      {shown.out && <FadeHandle clip={clip} end="out" left={tickToX(spans.outStartTick, viewport) - HANDLE_SIZE} onPressFade={onPressFade} />}
    </>
  );
}

export function AudioLane({ clips, peaks, viewport, gutter, tempoBpm, onPressFade, onPressCrossfade }: AudioLaneProps) {
  const faded = clips.filter(canFade).map((clip) => ({ clip, spans: fadeSpans(clip, tempoBpm) }));
  const joined = clips.filter(hasJoin).map((clip) => ({ clip, span: crossfadeSpan(clip, tempoBpm) }));
  const crossfaded = crossfadedEdges(clips);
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
            {joined.map(({ clip, span }) => (
              <CrossingLines key={clip.id} span={span} viewport={viewport} />
            ))}
          </WaveformFrame>
          {faded.map(({ clip, spans }) => (
            <FadeHandles
              key={clip.id}
              clip={clip}
              spans={spans}
              viewport={viewport}
              shown={{ in: !crossfaded.starts.has(clip.id), out: !crossfaded.ends.has(clip.id) }}
              onPressFade={onPressFade}
            />
          ))}
          {joined.map(({ clip, span }) => (
            <CrossfadeHandle key={clip.id} clip={clip} span={span} viewport={viewport} onPressCrossfade={onPressCrossfade} />
          ))}
        </div>
      )}
    </div>
  );
}
