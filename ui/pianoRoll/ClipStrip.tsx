import type { ClipId, ClipView } from "../bridge";
import { clipBlockName, clipBlocks } from "./clipBlocks";
import type { Viewport } from "./geometry";

export interface ClipStripProps {
  clips: readonly ClipView[];
  viewport: Viewport | null;
  gutter: number;
  ticksPerBar: number;
  selected: ClipId | null;
  onPress(clip: ClipId, event: React.MouseEvent<HTMLElement>): void;
}

const blockClass = (selected: boolean) => (selected ? "clip-block is-selected" : "clip-block");

export function ClipStrip({ clips, viewport, gutter, ticksPerBar, selected, onPress }: ClipStripProps) {
  const blocks = viewport ? clipBlocks(clips, viewport, ticksPerBar) : [];
  return (
    <div className="clip-strip">
      <ul className="clip-lane" role="list" aria-label="Clips" style={{ left: gutter }}>
        {blocks.map((block) => (
          <li
            key={block.id}
            className={blockClass(block.id === selected)}
            aria-label={clipBlockName(block)}
            aria-current={block.id === selected || undefined}
            style={{ left: block.left, width: block.width }}
            onMouseDown={(event) => onPress(block.id, event)}
          >
            {block.name}
          </li>
        ))}
      </ul>
    </div>
  );
}
