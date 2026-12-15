import type { ClipId, Tick, TrackId, TrackView } from "./bridge";
import { clickGivingKeysBack } from "./givingKeysBack";
import { SILENT_UNTIL_ITS_FILE_IS_BACK, overviewBlocks, placedClipName, type ClipBlock } from "./pianoRoll/clipBlocks";
import type { TickRange } from "./pianoRoll/geometry";
import { barOf, barsText } from "./pianoRoll/noteText";
import { songShare, songSpan, type SongSpan } from "./songMapPlaces";
import { trackColourStyle } from "./trackColours";

export interface SongMapProps {
  tracks: readonly TrackView[];
  showing: TrackId | null;
  lengthTicks: Tick;
  ticksPerBar: number;
  cycle: TickRange;
  cycling: boolean;
  playheadTick: Tick;
  selectedClip: ClipId | null;
  onShowClip(trackId: TrackId, clip: ClipId): void;
}

const percent = (share: number) => `${share}%`;

const placed = ({ left, width }: SongSpan) => ({
  left: percent(left),
  width: percent(width),
});

const blockClass = (block: ClipBlock, selected: boolean) =>
  ["song-map-block", block.missing && "is-missing", selected && "is-selected"].filter(Boolean).join(" ");

const blockTitle = (block: ClipBlock, trackName: string) => {
  const show = `Show ${trackName} in the editor at this clip, with it selected.`;
  return block.missing ? `${SILENT_UNTIL_ITS_FILE_IS_BACK} ${show}` : show;
};

interface LaneProps {
  track: TrackView;
  isShowing: boolean;
  lengthTicks: Tick;
  ticksPerBar: number;
  selectedClip: ClipId | null;
  onShowClip(clip: ClipId): void;
}

function Lane({ track, isShowing, lengthTicks, ticksPerBar, selectedClip, onShowClip }: LaneProps) {
  return (
    <li className={isShowing ? "song-map-row is-showing" : "song-map-row"} aria-current={isShowing || undefined} style={trackColourStyle(track.colour)}>
      <span className="song-map-name" title={track.name}>
        {track.name}
      </span>
      <ul className="song-map-lane" aria-label={`${track.name}: clips`}>
        {overviewBlocks(track.clips, lengthTicks, ticksPerBar).map((block) => {
          const selected = block.id === selectedClip;
          return (
            <li key={block.id} className="song-map-clip" style={placed(block)}>
              <button
                type="button"
                className={blockClass(block, selected)}
                aria-label={placedClipName(block)}
                aria-current={selected || undefined}
                title={blockTitle(block, track.name)}
                onClick={clickGivingKeysBack(() => onShowClip(block.id))}
              />
            </li>
          );
        })}
      </ul>
    </li>
  );
}

const cycleName = (cycle: TickRange, ticksPerBar: number) =>
  `Cycle, ${barsText(barOf(cycle.startTick, { ticksPerBar }), barOf(cycle.endTick - 1, { ticksPerBar }))}`;

function CycleBracket({ cycle, cycling, lengthTicks, ticksPerBar }: Pick<SongMapProps, "cycle" | "cycling" | "lengthTicks" | "ticksPerBar">) {
  const span = songSpan(cycle, lengthTicks);
  if (!span) return null;
  const name = cycleName(cycle, ticksPerBar);
  return <div className={cycling ? "song-map-cycle is-on" : "song-map-cycle"} role="img" aria-label={name} style={placed(span)} />;
}

export function SongMap({ tracks, showing, lengthTicks, ticksPerBar, cycle, cycling, playheadTick, selectedClip, onShowClip }: SongMapProps) {
  return (
    <section className="song-map" aria-label="Song map">
      <div className="song-map-body">
        <ul className="song-map-rows">
          {tracks.map((track) => (
            <Lane
              key={track.id}
              track={track}
              isShowing={track.id === showing}
              lengthTicks={lengthTicks}
              ticksPerBar={ticksPerBar}
              selectedClip={selectedClip}
              onShowClip={(clip) => onShowClip(track.id, clip)}
            />
          ))}
        </ul>
        <div className="song-map-over">
          <CycleBracket cycle={cycle} cycling={cycling} lengthTicks={lengthTicks} ticksPerBar={ticksPerBar} />
          <div className="song-map-playhead" aria-hidden="true" style={{ left: percent(songShare(playheadTick, lengthTicks)) }} />
        </div>
      </div>
    </section>
  );
}
