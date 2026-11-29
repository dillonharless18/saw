import type { ClipView } from "../bridge";
import { clipBlockName, clipBlocks } from "./clipBlocks";
import type { Viewport } from "./geometry";

export interface ClipStripProps {
  clips: readonly ClipView[];
  viewport: Viewport | null;
  gutter: number;
  ticksPerBar: number;
}

export function ClipStrip({ clips, viewport, gutter, ticksPerBar }: ClipStripProps) {
  const blocks = viewport ? clipBlocks(clips, viewport, ticksPerBar) : [];
  return (
    <div className="clip-strip">
      <ul className="clip-lane" role="list" aria-label="Clips" style={{ left: gutter }}>
        {blocks.map((block) => (
          <li key={block.id} className="clip-block" aria-label={clipBlockName(block)} style={{ left: block.left, width: block.width }}>
            {block.name}
          </li>
        ))}
      </ul>
    </div>
  );
}
