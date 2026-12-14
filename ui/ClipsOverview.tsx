import type { ClipId, Tick, TrackView } from "./bridge";
import { clickGivingKeysBack } from "./givingKeysBack";
import { SILENT_UNTIL_ITS_FILE_IS_BACK, overviewBlocks, placedClipName, type ClipBlock } from "./pianoRoll/clipBlocks";

interface ClipsOverviewProps {
  track: TrackView;
  lengthTicks: Tick;
  ticksPerBar: number;
  selectedClip: ClipId | null;
  onShowClip(clip: ClipId): void;
}

const percent = (share: number) => `${share}%`;

const overviewBlockClass = (block: ClipBlock, selected: boolean) =>
  ["track-clip-block", block.missing && "is-missing", selected && "is-selected"].filter(Boolean).join(" ");

const overviewBlockTitle = (block: ClipBlock, trackName: string) => {
  const show = `Show ${trackName} in the editor with this clip selected.`;
  return block.missing ? `${SILENT_UNTIL_ITS_FILE_IS_BACK} ${show}` : show;
};

export function ClipsOverview({ track, lengthTicks, ticksPerBar, selectedClip, onShowClip }: ClipsOverviewProps) {
  return (
    <ul className="track-clips" aria-label={`${track.name}: clips`}>
      {overviewBlocks(track.clips, lengthTicks, ticksPerBar).map((block) => {
        const selected = block.id === selectedClip;
        return (
          <li key={block.id} className="track-clip" style={{ left: percent(block.left), width: percent(block.width) }}>
            <button
              type="button"
              className={overviewBlockClass(block, selected)}
              aria-label={placedClipName(block)}
              aria-current={selected || undefined}
              title={overviewBlockTitle(block, track.name)}
              onClick={clickGivingKeysBack(() => onShowClip(block.id))}
            />
          </li>
        );
      })}
    </ul>
  );
}
