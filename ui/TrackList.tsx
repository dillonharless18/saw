import { useRef, useState } from "react";

import {
  AUDIO,
  playsOneNoteAtATime,
  type ClipId,
  type LevelView,
  type PluginsView,
  type Sound,
  type SoundView,
  type Tick,
  type TrackSetting,
  type TrackView,
} from "./bridge";
import { curveSetsIt, followed, type Followed } from "./automation";
import { Fader } from "./Fader";
import { LevelMeter } from "./LevelMeter";
import { MasterRow, type MasterRowProps } from "./MasterRow";
import { ReverbRow, type ReverbRowProps } from "./ReverbRow";
import { HARD_SIDE, PAN_CENTRE, panInWords } from "./pan";
import { MOST_SENT, NOTHING_SENT } from "./reverbSend";
import { Knob } from "./Knob";
import type { TrackHeads } from "./trackHeads";
import type { TrackSliders } from "./trackSliders";
import { MOST_GLIDE_MS } from "./model/toolRequests";
import { clickGivingKeysBack, choiceGivingKeysBack } from "./givingKeysBack";
import { NameBox, renamedUnlessKept } from "./NameBox";
import { NumberField } from "./NumberField";
import { EffectsList, EffectsMenu, type EffectActions } from "./TrackEffects";
import { PluginByName, TrackPlugin } from "./TrackPlugin";
import { EditSound, SoundByName } from "./TrackSoundButtons";
import { RESCAN_PLUGINS, choiceOf, editsSoundSettings, isAnotherChoice, showsChange, soundLineOf, pluginOptions, pluginValue, pluginsLine, soundValue, valueOf, type SoundChoice } from "./soundMenu";
import { SILENT_UNTIL_ITS_FILE_IS_BACK, overviewBlocks, placedClipName, type ClipBlock } from "./pianoRoll/clipBlocks";
import { anyWayFrom, usePointerDrag } from "./pianoRoll/pointerDrag";
import { dropLineAt, gapUnder, oneStepFrom, placeForGap, type DropLine, type Step, type TrackMove } from "./trackOrder";

export interface TrackListProps {
  tracks: readonly TrackView[];
  shown: number | null;
  othersShown: boolean;
  clipsShown: boolean;
  soundMenus: boolean;
  trackHeads: TrackHeads;
  restVolume: number;
  playheadTick: Tick;
  levels: readonly LevelView[];
  proposed: readonly number[];
  sounds: readonly SoundView[];
  plugins: PluginsView;
  lengthTicks: Tick;
  ticksPerBar: number;
  selectedClip: ClipId | null;
  onShow(trackId: number): void;
  onShowClip(trackId: number, clip: ClipId): void;
  onAdd(sound: Sound): void;
  onRename(trackId: number, name: string): Promise<boolean>;
  onDuplicate(trackId: number): void;
  onMove(trackId: number, place: number): Promise<unknown>;
  onSound(track: TrackView, choice: SoundChoice): void;
  onGlide(trackId: number, ms: number): void;
  onOpenPlugin(trackId: number): void;
  onOpenSound(trackId: number): void;
  effectActions: EffectActions;
  onDelete(trackId: number): void;
  onTrackSetting(trackId: number, setting: TrackSetting): Promise<void>;
  onOthersShown(othersShown: boolean): void;
  onClipsShown(clipsShown: boolean): void;
  onSoundMenus(soundMenus: boolean): void;
  master: MasterRowProps;
  reverb: ReverbRowProps;
  sliders: TrackSliders;
}

const isSecondClick = (event: React.MouseEvent) => event.detail > 1;

const onSingleClick = (action: () => void) => (event: React.MouseEvent<HTMLButtonElement>) => {
  if (isSecondClick(event)) return;
  clickGivingKeysBack(action)(event);
};

const isSpaceTap = (event: React.KeyboardEvent) => event.key === " " && !event.repeat;

interface SwitchProps {
  label: string;
  glyph?: React.ReactNode;
  owner?: string;
  fullName?: string;
  on: boolean;
  title: string;
  overruled?: boolean;
  onFlip(): void;
}

const flipsOnASpaceTap = (onFlip: () => void) => (event: React.KeyboardEvent) => {
  if (!isSpaceTap(event)) return;
  event.preventDefault();
  event.stopPropagation();
  onFlip();
};

const switchClass = (overruled: boolean, glyph: React.ReactNode) =>
  ["quiet track-switch", glyph !== undefined && "track-icon-switch", overruled && "is-overruled"].filter(Boolean).join(" ");

function Switch({ label, glyph, owner, fullName, on, title, overruled = false, onFlip }: SwitchProps) {
  return (
    <button
      type="button"
      className={switchClass(overruled, glyph)}
      aria-pressed={on}
      aria-label={fullName ?? (owner ? `${owner}: ${label.toLowerCase()}` : undefined)}
      title={overruled ? `${title} (No effect while \u201cShow other tracks\u201d is off.)` : title}
      onClick={clickGivingKeysBack(onFlip)}
      onKeyDown={flipsOnASpaceTap(onFlip)}
    >
      {glyph ?? label}
    </button>
  );
}

const NOTHING_CHOSEN = "";

const MOVE_HINT = " Drag it, or press \u2325\u2191 or \u2325\u2193, to move it up or down the tracks.";

const showTitle = (name: string, isShown: boolean, movable: boolean) =>
  `${isShown ? `${name} is showing in the editor` : `Show ${name} in the editor`}. Double-click or press F2 to rename it.${movable ? MOVE_HINT : ""}`;

const RENAME_KEY = "F2";

const nameKeysOf = (movable: boolean) => (movable ? `${RENAME_KEY} Alt+ArrowUp Alt+ArrowDown` : RENAME_KEY);

const MOVE_KEYS = new Map<string, Step>([
  ["ArrowUp", -1],
  ["ArrowDown", 1],
]);

const onlyOption = (event: React.KeyboardEvent) => event.altKey && !event.metaKey && !event.ctrlKey && !event.shiftKey;

const stepOf = (event: React.KeyboardEvent): Step | null => (onlyOption(event) ? (MOVE_KEYS.get(event.key) ?? null) : null);

const nameKeys = (startRename: () => void, onStep: (step: Step) => void) => (event: React.KeyboardEvent) => {
  const step = stepOf(event);
  if (step !== null) {
    event.preventDefault();
    event.stopPropagation();
    onStep(step);
    return;
  }
  if (event.key !== RENAME_KEY) return;
  event.preventDefault();
  startRename();
};

const foldTitle = ({ name, folded }: TrackView) =>
  folded ? `Open ${name} to show all its controls.` : `Fold ${name} down to its name, M, S and volume.`;

const muteTitle = ({ name, muted }: TrackView) => (muted ? `${name} is muted. Click to hear it again.` : `Mute ${name}.`);

const soloTitle = ({ name, soloed }: TrackView) =>
  soloed
    ? `${name} is soloed: tracks that are not soloed are silent. Click to end it.`
    : `Solo ${name}: hear it without the tracks that are not soloed.`;

const onOthersTitle = ({ name, shownOnOthers }: TrackView) =>
  shownOnOthers
    ? `${name}\u2019s notes are drawn behind the other tracks. Click to keep them to this track.`
    : `${name}\u2019s notes are drawn nowhere but on this track. Click to show them behind the others.`;

const othersHereTitle = ({ name, showsOthers }: TrackView) =>
  showsOthers
    ? `The other tracks\u2019 notes are drawn behind ${name}. Click to edit it on its own.`
    : `No other track\u2019s notes are drawn behind ${name}. Click to show them.`;

const deleteTitle = (name: string, several: boolean) =>
  several
    ? `Delete ${name} and its notes. \u2318Z brings it back.`
    : "A project keeps at least one track, so this one cannot be deleted.";

const clipsShownTitle = (clipsShown: boolean) =>
  clipsShown
    ? "Each track shows a strip of where its clips are; a click on a clip shows that track with the clip selected. Click to hide the strips."
    : "Click to show a strip under each track\u2019s menus of where its clips are.";

const soundMenusTitle = (soundMenus: boolean) =>
  soundMenus
    ? "Each track picks its sound from a menu, with Open plugin under it. Click to show plugins by name instead."
    : "Each plugin track shows its plugin\u2019s name, which opens it, and Change, which picks another sound. Click to pick sounds from menus instead.";

const allTracksTitle = (allShown: boolean) =>
  allShown
    ? "The other tracks\u2019 notes are drawn as outlines behind the track you are editing. Click to hide them all."
    : "No track\u2019s notes are drawn behind another. Click to show them again.";

interface TrackBlockProps {
  track: TrackView;
  isShown: boolean;
  isProposed: boolean;
  isRenaming: boolean;
  movable: boolean;
  sounds: readonly SoundView[];
  plugins: PluginsView;
  soundMenus: boolean;
  onShow(): void;
  onStep(step: Step): void;
  onGrab(event: React.MouseEvent): void;
  onStartRename(): void;
  onRenamed(): void;
  onRename: TrackListProps["onRename"];
  onSound: TrackListProps["onSound"];
  onGlide: TrackListProps["onGlide"];
  onOpenPlugin: TrackListProps["onOpenPlugin"];
  onOpenSound: TrackListProps["onOpenSound"];
  effectActions: EffectActions;
}

type TrackNameProps = Pick<
  TrackBlockProps,
  "track" | "isShown" | "isRenaming" | "movable" | "onShow" | "onStep" | "onStartRename" | "onRenamed" | "onRename"
>;

function TrackName({ track, isShown, isRenaming, movable, onShow, onStep, onStartRename, onRenamed, onRename }: TrackNameProps) {
  if (isRenaming) {
    return (
      <NameBox
        name={track.name}
        label="Track name"
        className="track-name-box"
        onDone={renamedUnlessKept(track.name, (name) => onRename(track.id, name), onRenamed)}
      />
    );
  }
  return (
    <button
      type="button"
      className={isShown ? "track is-shown" : "track"}
      data-track-id={track.id}
      aria-current={isShown ? "true" : undefined}
      title={showTitle(track.name, isShown, movable)}
      onClick={clickGivingKeysBack(onShow)}
      onDoubleClick={onStartRename}
      aria-keyshortcuts={nameKeysOf(movable)}
      onKeyDown={nameKeys(onStartRename, onStep)}
    >
      {track.name}
    </button>
  );
}

function Chevron() {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true" focusable="false" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
      <path d="M6 3.5 10.5 8 6 12.5" />
    </svg>
  );
}

interface FoldArrowProps {
  track: TrackView;
  onFold(): void;
}

function FoldArrow({ track, onFold }: FoldArrowProps) {
  return (
    <button
      type="button"
      className="quiet track-fold"
      aria-expanded={!track.folded}
      aria-label={`${track.name}: all controls`}
      title={foldTitle(track)}
      onClick={clickGivingKeysBack(onFold)}
      onKeyDown={flipsOnASpaceTap(onFold)}
    >
      <Chevron />
    </button>
  );
}

type TrackNameLineProps = TrackNameProps &
  Pick<TrackBlockProps, "isProposed" | "onGrab"> &
  Pick<FoldArrowProps, "onFold"> & { onTrackSetting: TrackListProps["onTrackSetting"] };

function TrackNameLine({ isProposed, onFold, onGrab, onTrackSetting, ...naming }: TrackNameLineProps) {
  return (
    <div className="track-head" onMouseDown={naming.isRenaming ? undefined : onGrab}>
      <FoldArrow track={naming.track} onFold={onFold} />
      <TrackName {...naming} />
      {isProposed && <ProposedMark track={naming.track} />}
      <MuteAndSolo track={naming.track} onTrackSetting={onTrackSetting} />
    </div>
  );
}

function MuteAndSolo({ track, onTrackSetting }: Pick<TrackMixProps, "track" | "onTrackSetting">) {
  return (
    <>
      <Switch
        label="M"
        fullName={`${track.name}: mute`}
        on={track.muted}
        title={muteTitle(track)}
        onFlip={() => onTrackSetting(track.id, { type: "muted", on: !track.muted })}
      />
      <Switch
        label="S"
        fullName={`${track.name}: solo`}
        on={track.soloed}
        title={soloTitle(track)}
        onFlip={() => onTrackSetting(track.id, { type: "soloed", on: !track.soloed })}
      />
    </>
  );
}

type TrackSoundLinesProps = Pick<
  TrackBlockProps,
  "track" | "sounds" | "plugins" | "soundMenus" | "onSound" | "onGlide" | "onOpenPlugin" | "onOpenSound" | "effectActions"
>;

function TrackSoundLines({ track, sounds, plugins, soundMenus, onSound, onGlide, onOpenPlugin, onOpenSound, effectActions }: TrackSoundLinesProps) {
  return (
    <>
      <div className="track-menus">
        <TrackSound track={track} sounds={sounds} plugins={plugins} soundMenus={soundMenus} onSound={onSound} onOpenPlugin={onOpenPlugin} onOpenSound={onOpenSound} />
        {showsChange(soundLineOf(track, soundMenus)) && <ChangeSound track={track} sounds={sounds} plugins={plugins} onSound={onSound} />}
        <EffectsMenu track={track} plugins={plugins} onEffect={effectActions.onEffect} />
      </div>
      {soundMenus && <TrackPlugin track={track} plugins={plugins} onOpenPlugin={onOpenPlugin} />}
      {soundMenus && editsSoundSettings(track) && <EditSound track={track} sounds={sounds} onOpenSound={onOpenSound} />}
      <EffectsList track={track} plugins={plugins} effectActions={effectActions} />
      {playsOneNoteAtATime(track, sounds) && <GlideField track={track} onGlide={onGlide} />}
    </>
  );
}

function ProposedMark({ track }: Pick<TrackBlockProps, "track">) {
  return (
    <span
      className="track-proposed"
      role="img"
      aria-label={`${track.name}: the open proposal changes this track`}
      title="The open proposal changes this track."
    >
      ●
    </span>
  );
}

type TrackSoundProps = Pick<TrackBlockProps, "track" | "sounds" | "plugins" | "soundMenus" | "onSound" | "onOpenPlugin" | "onOpenSound">;

function TrackSound({ track, sounds, plugins, soundMenus, onSound, onOpenPlugin, onOpenSound }: TrackSoundProps) {
  switch (soundLineOf(track, soundMenus)) {
    case "audio":
      return <AudioKind track={track} />;
    case "menu":
      return <SoundPicker track={track} sounds={sounds} plugins={plugins} onSound={onSound} />;
    case "pluginName":
      return <PluginByName track={track} plugins={plugins} onOpenPlugin={onOpenPlugin} />;
    case "soundName":
      return <SoundByName track={track} sounds={sounds} onOpenSound={onOpenSound} />;
  }
}

const WHOLE_MS = /^\d+$/;
const GLIDE_STEP_MS = 10;

function GlideField({ track, onGlide }: Pick<TrackBlockProps, "track" | "onGlide">) {
  return (
    <div className="track-glide">
      <NumberField
        label={`${track.name}: glide`}
        caption="Glide"
        value={track.glideMs}
        revision={track}
        min={0}
        max={MOST_GLIDE_MS}
        pattern={WHOLE_MS}
        range={`How long ${track.name} slides into a note that overlaps the one before: a whole number from 0 to ${MOST_GLIDE_MS} ms, 0 for no slide`}
        size={4}
        unit="ms"
        step={GLIDE_STEP_MS}
        onChange={(ms) => onGlide(track.id, ms)}
      />
    </div>
  );
}

function AudioKind({ track }: Pick<TrackBlockProps, "track">) {
  return (
    <span className="track-kind" title={`${track.name} is an audio track: it holds audio, not notes.`}>
      Audio
    </span>
  );
}

type SoundPickerProps = Pick<TrackBlockProps, "track" | "sounds" | "plugins" | "onSound">;

function SoundPicker({ track, sounds, plugins, onSound }: SoundPickerProps) {
  return (
    <select
      className="track-sound"
      aria-label={`${track.name}: sound`}
      title={`What ${track.name} plays its notes with: a built-in sound, or a plugin.`}
      value={valueOf(track)}
      onChange={choiceGivingKeysBack((value) => onSound(track, choiceOf(value)))}
    >
      <SoundOptions track={track} sounds={sounds} plugins={plugins} />
    </select>
  );
}

function ChangeSound({ track, sounds, plugins, onSound }: SoundPickerProps) {
  return (
    <select
      className="track-sound-change"
      aria-label={`${track.name}: change sound`}
      title={`Pick another sound or plugin for ${track.name}, or rescan for plugins.`}
      value={NOTHING_CHOSEN}
      onChange={choiceGivingKeysBack((value) => {
        if (isAnotherChoice(track, value)) onSound(track, choiceOf(value));
      })}
    >
      <option value={NOTHING_CHOSEN} disabled hidden>
        Change
      </option>
      <SoundOptions track={track} sounds={sounds} plugins={plugins} />
    </select>
  );
}

function SoundOptions({ track, sounds, plugins }: Omit<SoundPickerProps, "onSound">) {
  const line = pluginsLine(plugins);
  return (
    <>
      {sounds.map((sound) => (
        <option key={sound.id} value={soundValue(sound.id)}>
          {sound.name}
        </option>
      ))}
      <optgroup label="Plugins">
        {pluginOptions(track, plugins).map((plugin) => (
          <option key={plugin.id} value={pluginValue(plugin.id)}>
            {plugin.label}
          </option>
        ))}
        {line !== null && <option disabled>{line}</option>}
        <option value={RESCAN_PLUGINS}>Rescan plugins</option>
      </optgroup>
    </>
  );
}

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

function ClipsOverview({ track, lengthTicks, ticksPerBar, selectedClip, onShowClip }: ClipsOverviewProps) {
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

const setByCurve = ({ byCurve }: Followed, track: TrackView, setting: string) =>
  byCurve ? curveSetsIt(`${track.name}\u2019s ${setting}`) : undefined;

interface MixControlProps {
  track: TrackView;
  playheadTick: Tick;
  sliders: TrackSliders;
}

function PanControl({ track, playheadTick, sliders }: MixControlProps) {
  const pan = followed(track.pan, track.panCurve, playheadTick);
  return (
    <div className="track-pan">
      <Knob
        name={`${track.name}: pan`}
        label="Pan"
        arc="fromCentre"
        min={-HARD_SIDE}
        max={HARD_SIDE}
        rest={PAN_CENTRE}
        value={pan.value}
        setBy={setByCurve(pan, track, "pan")}
        readout={panInWords}
        title={(readout) => `${track.name}\u2019s pan: ${readout}. Drag up or down, or Option-click to centre it.`}
        onChange={(pan) => sliders.onPan(track.id, pan)}
        onDragStart={sliders.onDragStart}
        onDragEnd={sliders.onDragEnd}
      />
    </div>
  );
}

function SendControl({ track, playheadTick, sliders }: MixControlProps) {
  const send = followed(track.reverbSend, track.reverbSendCurve, playheadTick);
  return (
    <div className="track-send">
      <Knob
        name={`${track.name}: reverb send`}
        label="Send"
        arc="fromStart"
        min={NOTHING_SENT}
        max={MOST_SENT}
        rest={NOTHING_SENT}
        value={send.value}
        setBy={setByCurve(send, track, "reverb send")}
        readout={String}
        title={(readout) => `${track.name}\u2019s reverb send: ${readout}. Drag up or down, or Option-click to send nothing.`}
        onChange={(send) => sliders.onSend(track.id, send)}
        onDragStart={sliders.onDragStart}
        onDragEnd={sliders.onDragEnd}
      />
    </div>
  );
}

interface TrackMixProps {
  track: TrackView;
  heard: LevelView | undefined;
  restVolume: number;
  playheadTick: Tick;
  onTrackSetting: TrackListProps["onTrackSetting"];
  rowTools: React.ReactNode;
}

function TrackMix({ track, heard, restVolume, playheadTick, onTrackSetting, rowTools }: TrackMixProps) {
  const volume = followed(track.volume, track.volumeCurve, playheadTick);
  return (
    <div className="track-mix" role="group" aria-label={`${track.name}: mix`}>
      <div className="track-volume">
        <Fader
          name={`${track.name}: volume`}
          label="Vol"
          title={() => `${track.name}\u2019s volume: all the way up is as written. Option-click to put it back there.`}
          setBy={setByCurve(volume, track, "volume")}
          volume={volume.value}
          restVolume={restVolume}
          onVolume={(volume) => onTrackSetting(track.id, { type: "volume", volume })}
        />
        <LevelMeter name={track.name} heard={heard} />
      </div>
      {rowTools}
    </div>
  );
}

interface BehindSwitchesProps {
  track: TrackView;
  allShown: boolean;
  onTrackSetting: TrackListProps["onTrackSetting"];
}

function BehindSwitches({ track, allShown, onTrackSetting }: BehindSwitchesProps) {
  return (
    <div className="track-switches" role="group" aria-label={`${track.name}: other tracks\u2019 notes`}>
      <Switch
        label="On others"
        glyph={<OnOthersGlyph />}
        owner={track.name}
        on={track.shownOnOthers}
        overruled={!allShown}
        title={onOthersTitle(track)}
        onFlip={() => onTrackSetting(track.id, { type: "shownOnOthers", on: !track.shownOnOthers })}
      />
      <Switch
        label="Others here"
        glyph={<OthersHereGlyph />}
        owner={track.name}
        on={track.showsOthers}
        overruled={!allShown}
        title={othersHereTitle(track)}
        onFlip={() => onTrackSetting(track.id, { type: "showsOthers", on: !track.showsOthers })}
      />
    </div>
  );
}

function OnOthersGlyph() {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true" focusable="false" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
      <path d="M2 4.5h5M2 8h3.5M2 11.5h5" />
      <rect x="9.5" y="3" width="5" height="10" rx="1" strokeDasharray="2 1.5" />
    </svg>
  );
}

function OthersHereGlyph() {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true" focusable="false" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
      <rect x="1.5" y="3" width="5" height="10" rx="1" strokeDasharray="2 1.5" />
      <path d="M9 4.5h5M10.5 8H14M9 11.5h5" />
    </svg>
  );
}

interface RowToolsProps {
  name: string;
  several: boolean;
  onDuplicate(): void;
  onDelete(): void;
}

interface TrackToolProps {
  glyph: React.ReactNode;
  label: string;
  title: string;
  disabled?: boolean;
  apart?: boolean;
  onClick(event: React.MouseEvent<HTMLButtonElement>): void;
}

function TrackTool({ glyph, label, title, disabled, apart, onClick }: TrackToolProps) {
  return (
    <button
      type="button"
      className={`quiet track-tool${apart ? " track-tool-apart" : ""}`}
      aria-label={label}
      title={title}
      disabled={disabled}
      onClick={onClick}
    >
      {glyph}
    </button>
  );
}

function TrashCan() {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true" focusable="false" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
      <path d="M2.5 4h11M6 4V2.5h4V4M3.75 4l.75 9.5h7l.75-9.5M6.5 6.5v4.5M9.5 6.5v4.5" />
    </svg>
  );
}

function RowTools({ name, several, onDuplicate, onDelete }: RowToolsProps) {
  return (
    <>
      <TrackTool
        glyph="⧉"
        label={`Duplicate ${name}`}
        title={`Duplicate ${name}: a copy with the same notes, straight after it. \u2318Z takes it away.`}
        onClick={onSingleClick(onDuplicate)}
      />
      <TrackTool glyph={<TrashCan />} label={`Delete ${name}`} title={deleteTitle(name, several)} disabled={!several} apart onClick={onSingleClick(onDelete)} />
    </>
  );
}

type TrackToolsLineProps = BehindSwitchesProps &
  MixControlProps & {
    several: boolean;
    trackHeads: TrackHeads;
    rowTools: React.ReactNode;
  };

const toolsLineParts = ({ pan, send, notesBehind }: TrackHeads, several: boolean) => ({ pan, send, behind: several && notesBehind });

const holdsMoreThanRowTools = (heads: TrackHeads, several: boolean) => Object.values(toolsLineParts(heads, several)).some(Boolean);

function TrackToolsLine({ track, playheadTick, sliders, several, trackHeads, allShown, onTrackSetting, rowTools }: TrackToolsLineProps) {
  const { pan, send, behind } = toolsLineParts(trackHeads, several);
  return (
    <div className="track-tools">
      {pan && <PanControl track={track} playheadTick={playheadTick} sliders={sliders} />}
      {send && <SendControl track={track} playheadTick={playheadTick} sliders={sliders} />}
      {behind && <BehindSwitches track={track} allShown={allShown} onTrackSetting={onTrackSetting} />}
      {rowTools}
    </div>
  );
}

interface TrackRowProps
  extends Pick<
      TrackListProps,
      "restVolume" | "playheadTick" | "sounds" | "plugins" | "onRename" | "onSound" | "onGlide" | "onOpenPlugin" | "onOpenSound" | "effectActions" | "onTrackSetting" | "sliders" | "lengthTicks" | "ticksPerBar" | "selectedClip" | "onShowClip" | "clipsShown" | "soundMenus" | "trackHeads"
    >,
    Pick<TrackBlockProps, "track" | "isShown" | "isProposed" | "isRenaming" | "onStep" | "onGrab" | "onStartRename" | "onRenamed"> {
  heard: LevelView | undefined;
  isMoving: boolean;
  dropLine: DropLine;
  several: boolean;
  allShown: boolean;
  onShow(trackId: number): void;
  onDuplicate(trackId: number): void;
  onDelete(trackId: number): void;
}

const rowClass = (folded: boolean, isMoving: boolean, dropLine: DropLine) =>
  ["track-row", folded && "is-folded", isMoving && "is-moving", dropLine && `drops-${dropLine}`].filter(Boolean).join(" ");

function TrackRow({
  track,
  heard,
  isMoving,
  dropLine,
  onStep,
  onGrab,
  several,
  allShown,
  isRenaming,
  restVolume,
  playheadTick,
  onShow,
  onDuplicate,
  onDelete,
  onStartRename,
  onTrackSetting,
  sliders,
  lengthTicks,
  ticksPerBar,
  selectedClip,
  onShowClip,
  clipsShown,
  trackHeads,
  isShown,
  isProposed,
  onRenamed,
  onRename,
  ...sounding
}: TrackRowProps) {
  const { folded } = track;
  const toolsLineShown = !folded && holdsMoreThanRowTools(trackHeads, several);
  const rowTools = !isRenaming && (
    <RowTools name={track.name} several={several} onDuplicate={() => onDuplicate(track.id)} onDelete={() => onDelete(track.id)} />
  );
  return (
    <li className={rowClass(folded, isMoving, dropLine)}>
      <TrackNameLine
        track={track}
        isShown={isShown}
        isProposed={isProposed}
        isRenaming={isRenaming}
        movable={several}
        onShow={() => onShow(track.id)}
        onStep={onStep}
        onGrab={onGrab}
        onStartRename={onStartRename}
        onRenamed={onRenamed}
        onRename={onRename}
        onFold={() => onTrackSetting(track.id, { type: "folded", on: !folded })}
        onTrackSetting={onTrackSetting}
      />
      {!folded && <TrackSoundLines track={track} {...sounding} />}
      {clipsShown && !folded && (
        <ClipsOverview
          track={track}
          lengthTicks={lengthTicks}
          ticksPerBar={ticksPerBar}
          selectedClip={selectedClip}
          onShowClip={(clip) => onShowClip(track.id, clip)}
        />
      )}
      <TrackMix
        track={track}
        heard={heard}
        restVolume={restVolume}
        playheadTick={playheadTick}
        onTrackSetting={onTrackSetting}
        rowTools={!folded && !toolsLineShown && rowTools}
      />
      {toolsLineShown && (
        <TrackToolsLine
          track={track}
          playheadTick={playheadTick}
          sliders={sliders}
          several={several}
          trackHeads={trackHeads}
          allShown={allShown}
          onTrackSetting={onTrackSetting}
          rowTools={rowTools}
        />
      )}
    </li>
  );
}

const rowMiddles = (list: HTMLUListElement | null): number[] =>
  [...(list?.children ?? [])].map((row) => {
    const { top, height } = row.getBoundingClientRect();
    return top + height / 2;
  });

const nameButtonOf = (list: HTMLUListElement | null, trackId: number) =>
  list?.querySelector<HTMLButtonElement>(`button.track[data-track-id="${trackId}"]`) ?? null;

function useTrackMoves(tracks: readonly TrackView[], onMove: TrackListProps["onMove"]) {
  const rows = useRef<HTMLUListElement>(null);
  const [moving, setMoving] = useState<TrackMove | null>(null);
  const followPointer = usePointerDrag();

  function grab(from: number, event: React.MouseEvent) {
    if (event.button !== 0 || tracks.length < 2) return;
    const middles = rowMiddles(rows.current);
    const trackId = tracks[from].id;
    followPointer(anyWayFrom(event.clientX, event.clientY), {
      onDrag: (pointer) => setMoving({ from, gap: gapUnder(pointer.clientY, middles) }),
      onDrop(pointer) {
        const place = placeForGap(gapUnder(pointer.clientY, middles), from);
        if (place !== null) void onMove(trackId, place);
      },
      onEnd: () => setMoving(null),
    });
  }

  async function step(from: number, way: Step) {
    const place = oneStepFrom(from, way, tracks.length);
    if (place === null) return;
    const trackId = tracks[from].id;
    await onMove(trackId, place);
    nameButtonOf(rows.current, trackId)?.focus();
  }

  return { rows, moving, grab, step };
}

export function TrackList({
  tracks,
  shown,
  othersShown,
  clipsShown,
  soundMenus,
  trackHeads,
  restVolume,
  playheadTick,
  levels,
  proposed,
  sounds,
  plugins,
  lengthTicks,
  ticksPerBar,
  selectedClip,
  onShow,
  onShowClip,
  onAdd,
  onRename,
  onDuplicate,
  onMove,
  onSound,
  onGlide,
  onOpenPlugin,
  onOpenSound,
  effectActions,
  onDelete,
  onTrackSetting,
  onOthersShown,
  onClipsShown,
  onSoundMenus,
  master,
  reverb,
  sliders,
}: TrackListProps) {
  const [renaming, setRenaming] = useState<number | null>(null);
  const several = tracks.length > 1;
  const { rows, moving, grab, step } = useTrackMoves(tracks, onMove);
  return (
    <nav className="track-list" aria-label="Tracks">
      <div className="track-list-switches">
        {several && (
          <Switch
            label="Show other tracks"
            on={othersShown}
            title={allTracksTitle(othersShown)}
            onFlip={() => onOthersShown(!othersShown)}
          />
        )}
        <Switch label="Show clips" on={clipsShown} title={clipsShownTitle(clipsShown)} onFlip={() => onClipsShown(!clipsShown)} />
        <Switch label="Sound menus" on={soundMenus} title={soundMenusTitle(soundMenus)} onFlip={() => onSoundMenus(!soundMenus)} />
      </div>
      <ul className="track-rows" ref={rows}>
        {tracks.map((track, index) => (
          <TrackRow
            key={track.id}
            track={track}
            isMoving={moving?.from === index}
            dropLine={dropLineAt(index, moving, tracks.length)}
            onStep={(way) => step(index, way)}
            onGrab={(event) => grab(index, event)}
            heard={levels.find((level) => level.track === track.id)}
            isShown={track.id === shown}
            isProposed={proposed.includes(track.id)}
            isRenaming={renaming === track.id}
            several={several}
            allShown={othersShown}
            clipsShown={clipsShown}
            soundMenus={soundMenus}
            trackHeads={trackHeads}
            restVolume={restVolume}
            playheadTick={playheadTick}
            sounds={sounds}
            plugins={plugins}
            lengthTicks={lengthTicks}
            ticksPerBar={ticksPerBar}
            selectedClip={selectedClip}
            onShow={onShow}
            onShowClip={onShowClip}
            onRename={onRename}
            onDuplicate={onDuplicate}
            onSound={onSound}
            onGlide={onGlide}
            onOpenPlugin={onOpenPlugin}
            onOpenSound={onOpenSound}
            effectActions={effectActions}
            onDelete={onDelete}
            onTrackSetting={onTrackSetting}
            sliders={sliders}
            onStartRename={() => setRenaming(track.id)}
            onRenamed={() => setRenaming(null)}
          />
        ))}
      </ul>
      <select
        className="track-add"
        aria-label="Add track"
        title="Add a track that plays the sound you choose, or an audio track."
        value={NOTHING_CHOSEN}
        onChange={choiceGivingKeysBack(onAdd)}
      >
        <option value={NOTHING_CHOSEN} disabled hidden>
          Add track…
        </option>
        {sounds.map((sound) => (
          <option key={sound.id} value={sound.id}>
            {sound.name}
          </option>
        ))}
        <option value={AUDIO}>Audio</option>
      </select>
      <div className="bus-rows">
        <ReverbRow {...reverb} />
        <MasterRow {...master} />
      </div>
    </nav>
  );
}
