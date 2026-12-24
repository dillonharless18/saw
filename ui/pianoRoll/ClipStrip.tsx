import { useRef, useState } from "react";

import type { ClipId, ClipView, DuplicateClip, FadesEdit, MoveClip } from "../bridge";
import type { ReportUp } from "../drawnOverTheWindow";
import { useKeysBackOnceDrawn } from "../givingKeysBack";
import { MENU_KEYS, menuAskedFromKeys } from "../menuKeys";
import { canFade } from "./clipFades";
import { FadesDialog } from "./FadesDialog";
import { NameBox, renamedUnlessKept } from "../NameBox";
import { ClipMenu, type ClipMenuAt } from "./ClipMenu";
import { copiedToTrack, movedToTrack, noTrackToSendTo, type TrackChoice } from "./clipToTrack";
import { SILENT_UNTIL_ITS_FILE_IS_BACK, clipBlockName, clipBlocks, drawnBlock, placedClipName, proposedBlock, repeatBlocks, type ClipBlock, type DrawnBlock } from "./clipBlocks";
import type { TickRange, Viewport } from "./geometry";
import type { PeaksHeld } from "./usePeaks";
import { Waveform, WaveformFrame } from "./WaveformDrawing";

export interface ClipStripProps {
  clips: readonly ClipView[];
  peaks: PeaksHeld;
  viewport: Viewport | null;
  gutter: number;
  ticksPerBar: number;
  selected: ClipId | null;
  moving: ClipId | null;
  resizing: ClipId | null;
  looping: ClipId | null;
  drawing: TickRange | null;
  proposed: readonly TickRange[];
  onPress(clip: ClipId, event: React.MouseEvent<HTMLElement>): void;
  onPressStart(clip: ClipId, event: React.MouseEvent<HTMLElement>): void;
  onPressEnd(clip: ClipId, event: React.MouseEvent<HTMLElement>): void;
  onPressLoop(clip: ClipId, event: React.MouseEvent<HTMLElement>): void;
  onPressRepeats(clip: ClipId): void;
  onPressEmpty(event: React.MouseEvent<HTMLElement>): void;
  onRename(clip: ClipId, name: string): Promise<boolean>;
  tracksToSendTo: readonly TrackChoice[];
  onMoveToTrack(move: MoveClip): void;
  onCopyToTrack(copy: DuplicateClip): void;
  onSetFades(edits: FadesEdit[]): void;
  onFadesUp: ReportUp;
}

export const NOTES_HAVE_NO_FADES = "A clip of notes has no fades: only an audio clip fades in and out.";

interface OpenMenu {
  clip: ClipId;
  at: ClipMenuAt;
}

function OpenClipMenu({ open, clips, tracks, onMoveToTrack, onCopyToTrack, onFades, onClose }: {
  open: OpenMenu | null;
  clips: readonly ClipView[];
  tracks: readonly TrackChoice[];
  onMoveToTrack: ClipStripProps["onMoveToTrack"];
  onCopyToTrack: ClipStripProps["onCopyToTrack"];
  onFades(clip: ClipId): void;
  onClose(): void;
}) {
  const clip = open && clips.find((each) => each.id === open.clip);
  if (!open || !clip) return null;
  return (
    <ClipMenu
      at={open.at}
      tracks={tracks}
      noTrack={noTrackToSendTo(clip)}
      onMoveToTrack={(track) => onMoveToTrack(movedToTrack(clip, track))}
      onCopyToTrack={(track) => onCopyToTrack(copiedToTrack(clip, track))}
      noFades={canFade(clip) ? null : NOTES_HAVE_NO_FADES}
      onFades={() => onFades(clip.id)}
      onClose={onClose}
    />
  );
}

function OpenFades({ clip, onSetFades, onFadesUp, onClose }: { clip: ClipView | undefined; onClose(): void } & Pick<ClipStripProps, "onSetFades" | "onFadesUp">) {
  if (!clip || !canFade(clip)) return null;
  return <FadesDialog clip={clip} onSetFades={onSetFades} onFadesUp={onFadesUp} onClose={onClose} />;
}

interface BlockMarks {
  missing: boolean;
  selected: boolean;
  renaming: boolean;
  moving: boolean;
  resizing: boolean;
  looping: boolean;
}

const MARK_CLASSES: readonly [keyof BlockMarks, string][] = [
  ["missing", "is-missing"],
  ["selected", "is-selected"],
  ["renaming", "is-renaming"],
  ["moving", "is-moving"],
  ["resizing", "is-resizing"],
  ["looping", "is-looping"],
];

const blockClass = (marks: BlockMarks) => ["clip-block", ...MARK_CLASSES.filter(([mark]) => marks[mark]).map(([, name]) => name)].join(" ");

const HOW_TO_CHANGE_IT = "Drag to move it. Double-click to rename it. Right-click or press Shift-F10 for more.";

const blockTitle = (block: ClipBlock) => (block.missing ? `${SILENT_UNTIL_ITS_FILE_IS_BACK} ${HOW_TO_CHANGE_IT}` : HOW_TO_CHANGE_IT);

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

const EDGE_HANDLE_STYLE: React.CSSProperties = { position: "absolute", width: 6, cursor: "ew-resize" };

const START_HANDLE_STYLE: React.CSSProperties = { ...EDGE_HANDLE_STYLE, left: 0, top: 0, height: "100%" };

const END_HANDLE_STYLE: React.CSSProperties = { ...EDGE_HANDLE_STYLE, right: 0, bottom: 0, height: "50%" };

const LOOP_HANDLE_STYLE: React.CSSProperties = { position: "absolute", width: 6, right: 0, top: 0, height: "50%", cursor: "alias" };

interface EdgeHandleProps {
  className: string;
  title: string;
  style: React.CSSProperties;
  onPress(event: React.MouseEvent<HTMLElement>): void;
}

function EdgeHandle({ className, title, style, onPress }: EdgeHandleProps) {
  return (
    <span
      className={className}
      title={title}
      style={style}
      onMouseDown={(event) => {
        event.stopPropagation();
        onPress(event);
      }}
    />
  );
}

const hasClip = (clips: readonly ClipView[], id: ClipId) => clips.some((clip) => clip.id === id);

const onABlock = (target: EventTarget) => target instanceof Element && target.closest(".clip-block, .clip-repeats") !== null;

function Repeats({ clips, viewport, ticksPerBar, onPressRepeats }: Pick<ClipStripProps, "clips" | "viewport" | "ticksPerBar" | "onPressRepeats">) {
  const blocks = viewport ? repeatBlocks(clips, viewport, ticksPerBar) : [];
  return blocks.map((block) => (
    <li
      key={`repeats-${block.id}`}
      className="clip-repeats"
      aria-label={clipBlockName(block)}
      title="Repeats of the clip before it: change that clip to change them."
      style={{ left: block.left, width: block.width }}
      onMouseDown={(event) => {
        if (event.button !== 0) return;
        event.preventDefault();
        onPressRepeats(block.id);
      }}
    />
  ));
}

function BlockWaveform({ clip, peaks, viewport, block }: { clip: ClipView | undefined; peaks: PeaksHeld; viewport: Viewport; block: ClipBlock }) {
  if (!clip?.waveform) return null;
  return (
    <WaveformFrame width={block.width} className="clip-waveform">
      <Waveform clip={clip} peaks={peaks} axis={viewport} left={block.left} />
    </WaveformFrame>
  );
}

function DashedBlock({ block, className }: { block: DrawnBlock; className: string }) {
  return <li className={`clip-block ${className}`} aria-label={clipBlockName(block)} style={{ left: block.left, width: block.width }} />;
}

function DrawnClip({ drawing, viewport, ticksPerBar }: Pick<ClipStripProps, "drawing" | "viewport" | "ticksPerBar">) {
  const drawn = drawing && viewport && drawnBlock(drawing, viewport, ticksPerBar);
  if (!drawn) return null;
  return <DashedBlock block={drawn} className="is-drawing" />;
}

function ProposedClips({ proposed, viewport, ticksPerBar }: Pick<ClipStripProps, "proposed" | "viewport" | "ticksPerBar">) {
  const blocks = viewport ? proposed.flatMap((span) => proposedBlock(span, viewport, ticksPerBar) ?? []) : [];
  return blocks.map((block) => <DashedBlock key={block.firstBar} block={block} className="is-proposed" />);
}

export function ClipStrip({
  clips,
  peaks,
  viewport,
  gutter,
  ticksPerBar,
  selected,
  moving,
  resizing,
  looping,
  drawing,
  proposed,
  onPress,
  onPressStart,
  onPressEnd,
  onPressLoop,
  onPressRepeats,
  onPressEmpty,
  onRename,
  tracksToSendTo,
  onMoveToTrack,
  onCopyToTrack,
  onSetFades,
  onFadesUp,
}: ClipStripProps) {
  const [renaming, setRenaming] = useState<ClipId | null>(null);
  const [menu, setMenu] = useState<OpenMenu | null>(null);
  const [fadesOf, setFadesOf] = useState<ClipId | null>(null);
  const keyOpener = useRef<HTMLElement | null>(null);
  if (menu && !hasClip(clips, menu.clip)) setMenu(null);
  if (fadesOf !== null && !hasClip(clips, fadesOf)) setFadesOf(null);
  const giveTheKeyboardBackFromTheMenu = () => keyOpener.current?.focus();
  const giveTheKeyboardBackOnceNothingIsInert = useKeysBackOnceDrawn(keyOpener);
  const blocks = viewport ? clipBlocks(clips, viewport, ticksPerBar) : [];
  return (
    <div
      className="clip-strip"
      onMouseDown={(event) => {
        if (!onABlock(event.target)) onPressEmpty(event);
      }}
    >
      <ul className="clip-lane" role="list" aria-label="Clips" title="Drag across bars to draw an empty clip." style={{ left: gutter }}>
        {blocks.map((block) => {
          const isRenaming = block.id === renaming;
          return (
            <li
              key={block.id}
              className={blockClass({
                missing: block.missing,
                selected: block.id === selected,
                renaming: isRenaming,
                moving: block.id === moving,
                resizing: block.id === resizing,
                looping: block.id === looping,
              })}
              aria-label={placedClipName(block)}
              aria-current={block.id === selected || undefined}
              title={blockTitle(block)}
              style={{ left: block.left, width: block.width }}
              onMouseDown={isRenaming ? undefined : (event) => onPress(block.id, event)}
              onDoubleClick={() => setRenaming(block.id)}
              tabIndex={0}
              aria-keyshortcuts={MENU_KEYS}
              onContextMenu={(event) => {
                event.preventDefault();
                keyOpener.current = null;
                setMenu({ clip: block.id, at: { x: event.clientX, y: event.clientY } });
              }}
              onKeyDown={(event) => {
                if (isRenaming) return;
                const asked = menuAskedFromKeys(event, () => event.currentTarget);
                if (asked === null) return;
                keyOpener.current = event.currentTarget;
                setMenu({ clip: block.id, at: asked });
              }}
            >
              {viewport && <BlockWaveform clip={clips.find((clip) => clip.id === block.id)} peaks={peaks} viewport={viewport} block={block} />}
              <BlockName block={block} renaming={isRenaming} onRename={onRename} onRenamed={() => setRenaming(null)} />
              {!isRenaming && (
                <>
                  <EdgeHandle
                    className="clip-start-handle"
                    title="Drag to change where it starts."
                    style={START_HANDLE_STYLE}
                    onPress={(event) => onPressStart(block.id, event)}
                  />
                  <EdgeHandle
                    className="clip-loop-handle"
                    title="Drag to loop it."
                    style={LOOP_HANDLE_STYLE}
                    onPress={(event) => onPressLoop(block.id, event)}
                  />
                  <EdgeHandle
                    className="clip-end-handle"
                    title="Drag to change where it ends."
                    style={END_HANDLE_STYLE}
                    onPress={(event) => onPressEnd(block.id, event)}
                  />
                </>
              )}
            </li>
          );
        })}
        <Repeats clips={clips} viewport={viewport} ticksPerBar={ticksPerBar} onPressRepeats={onPressRepeats} />
        <ProposedClips proposed={proposed} viewport={viewport} ticksPerBar={ticksPerBar} />
        <DrawnClip drawing={drawing} viewport={viewport} ticksPerBar={ticksPerBar} />
      </ul>
      <OpenClipMenu
        open={menu}
        clips={clips}
        tracks={tracksToSendTo}
        onMoveToTrack={onMoveToTrack}
        onCopyToTrack={onCopyToTrack}
        onFades={setFadesOf}
        onClose={() => {
          setMenu(null);
          giveTheKeyboardBackFromTheMenu();
        }}
      />
      <OpenFades
        clip={clips.find((clip) => clip.id === fadesOf)}
        onSetFades={onSetFades}
        onFadesUp={onFadesUp}
        onClose={() => {
          setFadesOf(null);
          giveTheKeyboardBackOnceNothingIsInert();
        }}
      />
    </div>
  );
}
