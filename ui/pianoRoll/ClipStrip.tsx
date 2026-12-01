import { useState } from "react";

import type { ClipId, ClipView } from "../bridge";
import { NameBox, renamedUnlessKept } from "../NameBox";
import { clipBlockName, clipBlocks, type ClipBlock } from "./clipBlocks";
import type { Viewport } from "./geometry";

export interface ClipStripProps {
  clips: readonly ClipView[];
  viewport: Viewport | null;
  gutter: number;
  ticksPerBar: number;
  selected: ClipId | null;
  moving: ClipId | null;
  onPress(clip: ClipId, event: React.MouseEvent<HTMLElement>): void;
  onRename(clip: ClipId, name: string): Promise<boolean>;
}

const blockClass = (selected: boolean, renaming: boolean, moving: boolean) =>
  ["clip-block", selected && "is-selected", renaming && "is-renaming", moving && "is-moving"].filter(Boolean).join(" ");

interface BlockNameProps {
  block: ClipBlock;
  renaming: boolean;
  onRename: ClipStripProps["onRename"];
  onRenamed(): void;
}

function BlockName({ block, renaming, onRename, onRenamed }: BlockNameProps) {
  if (!renaming) return block.name;
  return (
    <NameBox
      name={block.name}
      label="Clip name"
      className="clip-name-box"
      onDone={renamedUnlessKept(block.name, (name) => onRename(block.id, name), onRenamed)}
    />
  );
}

export function ClipStrip({ clips, viewport, gutter, ticksPerBar, selected, moving, onPress, onRename }: ClipStripProps) {
  const [renaming, setRenaming] = useState<ClipId | null>(null);
  const blocks = viewport ? clipBlocks(clips, viewport, ticksPerBar) : [];
  return (
    <div className="clip-strip">
      <ul className="clip-lane" role="list" aria-label="Clips" style={{ left: gutter }}>
        {blocks.map((block) => {
          const isRenaming = block.id === renaming;
          return (
            <li
              key={block.id}
              className={blockClass(block.id === selected, isRenaming, block.id === moving)}
              aria-label={clipBlockName(block)}
              aria-current={block.id === selected || undefined}
              title="Drag to move it. Double-click to rename it."
              style={{ left: block.left, width: block.width }}
              onMouseDown={isRenaming ? undefined : (event) => onPress(block.id, event)}
              onDoubleClick={() => setRenaming(block.id)}
            >
              <BlockName block={block} renaming={isRenaming} onRename={onRename} onRenamed={() => setRenaming(null)} />
            </li>
          );
        })}
      </ul>
    </div>
  );
}
