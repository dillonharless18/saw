import { useState } from "react";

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
import { Slider } from "./Slider";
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

export interface TrackListProps {
  tracks: readonly TrackView[];
  shown: number | null;
  othersShown: boolean;
  clipsShown: boolean;
  soundMenus: boolean;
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

function Switch({ label, owner, fullName, on, title, overruled = false, onFlip }: SwitchProps) {
  return (
    <button
      type="button"
      className={overruled ? "quiet track-switch is-overruled" : "quiet track-switch"}
      aria-pressed={on}
      aria-label={fullName ?? (owner ? `${owner}: ${label.toLowerCase()}` : undefined)}
      title={overruled ? `${title} (No effect while \u201cShow other tracks\u201d is off.)` : title}
      onClick={clickGivingKeysBack(onFlip)}
      onKeyDown={flipsOnASpaceTap(onFlip)}
    >
      {label}
    </button>
  );
}

const NOTHING_CHOSEN = "";

const showTitle = (name: string, isShown: boolean) =>
  `${isShown ? `${name} is showing in the editor` : `Show ${name} in the editor`}. Double-click or press F2 to rename it.`;

const RENAME_KEY = "F2";

const renamesOnTheRenameKey = (startRename: () => void) => (event: React.KeyboardEvent) => {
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
  sounds: readonly SoundView[];
  plugins: PluginsView;
  soundMenus: boolean;
  onShow(): void;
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
  "track" | "isShown" | "isRenaming" | "onShow" | "onStartRename" | "onRenamed" | "onRename"
>;

function TrackName({ track, isShown, isRenaming, onShow, onStartRename, onRenamed, onRename }: TrackNameProps) {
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
      aria-current={isShown ? "true" : undefined}
      title={showTitle(track.name, isShown)}
      onClick={clickGivingKeysBack(onShow)}
      onDoubleClick={onStartRename}
      aria-keyshortcuts={RENAME_KEY}
      onKeyDown={renamesOnTheRenameKey(onStartRename)}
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

type TrackNameLineProps = TrackNameProps & Pick<TrackBlockProps, "isProposed"> & Pick<FoldArrowProps, "onFold">;

function TrackNameLine({ isProposed, onFold, ...naming }: TrackNameLineProps) {
  return (
    <div className="track-head">
      <FoldArrow track={naming.track} onFold={onFold} />
      <TrackName {...naming} />
      {isProposed && <ProposedMark track={naming.track} />}
    </div>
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
        <EffectsMenu track={track} plugins={plugins} onEffect={effectActions.onEffect} />
      </div>
      {soundMenus && <TrackPlugin track={track} plugins={plugins} onOpenPlugin={onOpenPlugin} />}
      {soundMenus && editsSoundSettings(track) && <EditSound track={track} sounds={sounds} onOpenSound={onOpenSound} />}
      <ChangeLine track={track} sounds={sounds} plugins={plugins} soundMenus={soundMenus} onSound={onSound} />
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

function ChangeLine({ track, sounds, plugins, soundMenus, onSound }: SoundPickerProps & Pick<TrackBlockProps, "soundMenus">) {
  if (!showsChange(soundLineOf(track, soundMenus))) return null;
  return (
    <div className="track-plugin-row">
      <ChangeSound track={track} sounds={sounds} plugins={plugins} onSound={onSound} />
    </div>
  );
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

interface TrackMixProps {
  track: TrackView;
  heard: LevelView | undefined;
  restVolume: number;
  playheadTick: Tick;
  onTrackSetting: TrackListProps["onTrackSetting"];
  sliders: TrackSliders;
}

function TrackMix({ track, heard, restVolume, playheadTick, onTrackSetting, sliders }: TrackMixProps) {
  const { folded } = track;
  const volume = followed(track.volume, track.volumeCurve, playheadTick);
  const pan = followed(track.pan, track.panCurve, playheadTick);
  const send = followed(track.reverbSend, track.reverbSendCurve, playheadTick);
  const setBy = ({ byCurve }: Followed, setting: string) => (byCurve ? curveSetsIt(`${track.name}\u2019s ${setting}`) : undefined);
  return (
    <div className="track-mix" role="group" aria-label={`${track.name}: mix`}>
      <div className="track-volume">
        <Fader
          name={`${track.name}: volume`}
          label="Vol"
          title={() => `${track.name}\u2019s volume: all the way up is as written. Option-click to put it back there.`}
          setBy={setBy(volume, "volume")}
          volume={volume.value}
          restVolume={restVolume}
          onVolume={(volume) => onTrackSetting(track.id, { type: "volume", volume })}
        />
        <LevelMeter name={track.name} heard={heard} />
      </div>
      <Switch
        label="M"
        fullName={`${track.name}: mute`}
        on={track.muted}
        title={muteTitle(track)}
        onFlip={() => onTrackSetting(track.id, { type: "muted", on: !track.muted })}
      />
      {!folded && (
        <div className="track-pan">
          <Slider
            name={`${track.name}: pan`}
            label="Pan"
            min={-HARD_SIDE}
            max={HARD_SIDE}
            rest={PAN_CENTRE}
            value={pan.value}
            setBy={setBy(pan, "pan")}
            readout={panInWords}
            title={(readout) => `${track.name}\u2019s pan: ${readout}. Option-click to centre it.`}
            onChange={(pan) => sliders.onPan(track.id, pan)}
            onDragStart={sliders.onDragStart}
            onDragEnd={sliders.onDragEnd}
          />
        </div>
      )}
      <Switch
        label="S"
        fullName={`${track.name}: solo`}
        on={track.soloed}
        title={soloTitle(track)}
        onFlip={() => onTrackSetting(track.id, { type: "soloed", on: !track.soloed })}
      />
      {!folded && (
        <div className="track-send">
          <Slider
            name={`${track.name}: reverb send`}
            label="Send"
            min={NOTHING_SENT}
            max={MOST_SENT}
            rest={NOTHING_SENT}
            value={send.value}
            setBy={setBy(send, "reverb send")}
            readout={String}
            title={(readout) => `${track.name}\u2019s reverb send: ${readout}. Option-click to send nothing.`}
            onChange={(send) => sliders.onSend(track.id, send)}
            onDragStart={sliders.onDragStart}
            onDragEnd={sliders.onDragEnd}
          />
        </div>
      )}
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
        owner={track.name}
        on={track.shownOnOthers}
        overruled={!allShown}
        title={onOthersTitle(track)}
        onFlip={() => onTrackSetting(track.id, { type: "shownOnOthers", on: !track.shownOnOthers })}
      />
      <Switch
        label="Others here"
        owner={track.name}
        on={track.showsOthers}
        overruled={!allShown}
        title={othersHereTitle(track)}
        onFlip={() => onTrackSetting(track.id, { type: "showsOthers", on: !track.showsOthers })}
      />
    </div>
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
  Pick<TrackBlockProps, "isRenaming"> & {
    several: boolean;
    onDuplicate(trackId: number): void;
    onDelete(trackId: number): void;
  };

function TrackToolsLine({ track, several, allShown, isRenaming, onTrackSetting, onDuplicate, onDelete }: TrackToolsLineProps) {
  return (
    <div className="track-tools">
      {several && <BehindSwitches track={track} allShown={allShown} onTrackSetting={onTrackSetting} />}
      {!isRenaming && (
        <RowTools
          name={track.name}
          several={several}
          onDuplicate={() => onDuplicate(track.id)}
          onDelete={() => onDelete(track.id)}
        />
      )}
    </div>
  );
}

interface TrackRowProps
  extends Pick<
      TrackListProps,
      "restVolume" | "playheadTick" | "sounds" | "plugins" | "onRename" | "onSound" | "onGlide" | "onOpenPlugin" | "onOpenSound" | "effectActions" | "onTrackSetting" | "sliders" | "lengthTicks" | "ticksPerBar" | "selectedClip" | "onShowClip" | "clipsShown" | "soundMenus"
    >,
    Pick<TrackBlockProps, "track" | "isShown" | "isProposed" | "isRenaming" | "onStartRename" | "onRenamed"> {
  heard: LevelView | undefined;
  several: boolean;
  allShown: boolean;
  onShow(trackId: number): void;
  onDuplicate(trackId: number): void;
  onDelete(trackId: number): void;
}

function TrackRow({
  track,
  heard,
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
  isShown,
  isProposed,
  onRenamed,
  onRename,
  ...sounding
}: TrackRowProps) {
  return (
    <li className={track.folded ? "track-row is-folded" : "track-row"}>
      <TrackNameLine
        track={track}
        isShown={isShown}
        isProposed={isProposed}
        isRenaming={isRenaming}
        onShow={() => onShow(track.id)}
        onStartRename={onStartRename}
        onRenamed={onRenamed}
        onRename={onRename}
        onFold={() => onTrackSetting(track.id, { type: "folded", on: !track.folded })}
      />
      {!track.folded && <TrackSoundLines track={track} {...sounding} />}
      {clipsShown && !track.folded && (
        <ClipsOverview
          track={track}
          lengthTicks={lengthTicks}
          ticksPerBar={ticksPerBar}
          selectedClip={selectedClip}
          onShowClip={(clip) => onShowClip(track.id, clip)}
        />
      )}
      <TrackMix track={track} heard={heard} restVolume={restVolume} playheadTick={playheadTick} onTrackSetting={onTrackSetting} sliders={sliders} />
      {!track.folded && (
        <TrackToolsLine
          track={track}
          several={several}
          allShown={allShown}
          isRenaming={isRenaming}
          onTrackSetting={onTrackSetting}
          onDuplicate={onDuplicate}
          onDelete={onDelete}
        />
      )}
    </li>
  );
}

export function TrackList({
  tracks,
  shown,
  othersShown,
  clipsShown,
  soundMenus,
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
      <ul className="track-rows">
        {tracks.map((track) => (
          <TrackRow
            key={track.id}
            track={track}
            heard={levels.find((level) => level.track === track.id)}
            isShown={track.id === shown}
            isProposed={proposed.includes(track.id)}
            isRenaming={renaming === track.id}
            several={several}
            allShown={othersShown}
            clipsShown={clipsShown}
            soundMenus={soundMenus}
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
