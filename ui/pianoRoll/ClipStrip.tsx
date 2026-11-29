import type { ClipView } from "../bridge";
import { clipBlockName, clipBlocks } from "./clipBlocks";
import type { Meter, Viewport } from "./geometry";

export interface ClipStripProps {
  clips: readonly ClipView[];
  viewport: Viewport | null;
  gutter: number;
  meter: Meter;
  lengthTicks: number;
}

export function ClipStrip({ clips, viewport, gutter, meter, lengthTicks }: ClipStripProps) {
  const blocks = viewport ? clipBlocks(clips, viewport, meter.ticksPerBar, lengthTicks) : [];
  return (
    <div className="clip-strip">
      <ul className="clip-lane" aria-label="Clips" style={{ left: gutter }}>
        {blocks.map((block) => (
          <li key={block.id} className="clip-block" aria-label={clipBlockName(block)} style={{ left: block.left, width: block.width }} />
        ))}
      </ul>
    </div>
  );
}
