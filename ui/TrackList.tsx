import { useState } from "react";

import {
  AUDIO,
  isAudioTrack,
  playsOneNoteAtATime,
  type ClipId,
  type PluginsView,
  type Sound,
  type SoundView,
  type Tick,
  type TrackSetting,
  type TrackView,
} from "./bridge";
import { curveSetsIt, followed, type Followed } from "./automation";
import { Fader } from "./Fader";
import { MasterRow, type MasterRowProps } from "./MasterRow";
import { ReverbRow, type ReverbRowProps } from "./ReverbRow";
import { HARD_SIDE, PAN_CENTRE, panInWords } from "./pan";
import { MOST_SENT, NOTHING_SENT } from "./reverbSend";
import { Slider } from "./Slider";
import type { TrackSliders } from "./trackSliders";
import { MOST_GLIDE_MS } from "./model/toolRequests";
import { NameBox, renamedUnlessKept } from "./NameBox";
import { NumberField } from "./NumberField";
import { RESCAN_PLUGINS, choiceOf, pluginIsMissing, pluginOptions, pluginValue, pluginsLine, soundValue, valueOf, type SoundChoice } from "./soundMenu";
import { SILENT_UNTIL_ITS_FILE_IS_BACK, overviewBlocks, placedClipName, type ClipBlock } from "./pianoRoll/clipBlocks";

export interface TrackListProps {
  tracks: readonly TrackView[];
  shown: number | null;
  othersShown: boolean;
  restVolume: number;
  playheadTick: Tick;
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
  onDelete(trackId: number): void;
  onTrackSetting(trackId: number, setting: TrackSetting): Promise<void>;
  onOthersShown(othersShown: boolean): void;
  master: MasterRowProps;
  reverb: ReverbRowProps;
  sliders: TrackSliders;
}

const isPointerClick = (event: React.MouseEvent) => event.detail > 0;

const isSecondClick = (event: React.MouseEvent) => event.detail > 1;

const clickGivingKeysBack = (action: () => void) => (event: React.MouseEvent<HTMLButtonElement>) => {
  if (isPointerClick(event)) event.currentTarget.blur();
  action();
};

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

function Switch({ label, owner, fullName, on, title, overruled = false, onFlip }: SwitchProps) {
  return (
    <button
      type="button"
      className={overruled ? "quiet track-switch is-overruled" : "quiet track-switch"}
      aria-pressed={on}
      aria-label={fullName ?? (owner ? `${owner}: ${label.toLowerCase()}` : undefined)}
      title={overruled ? `${title} (No effect while \u201cShow other tracks\u201d is off.)` : title}
      onClick={clickGivingKeysBack(onFlip)}
      onKeyDown={(event) => {
        if (!isSpaceTap(event)) return;
        event.preventDefault();
        event.stopPropagation();
        onFlip();
      }}
    >
      {label}
    </button>
  );
}

const NOTHING_CHOSEN = "";

const choiceGivingKeysBack = (action: (chosen: string) => void) => (event: React.ChangeEvent<HTMLSelectElement>) => {
  event.target.blur();
  action(event.target.value);
};

const showTitle = (name: string, isShown: boolean) =>
  `${isShown ? `${name} is showing in the editor` : `Show ${name} in the editor`}. Double-click to rename it.`;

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

const allTracksTitle = (allShown: boolean) =>
  allShown
    ? "The other tracks\u2019 notes are drawn as outlines behind the track you are editing. Click to hide them all."
    : "No track\u2019s notes are drawn behind another. Click to show them again.";

interface TrackHeadProps {
  track: TrackView;
  isShown: boolean;
  isProposed: boolean;
  isRenaming: boolean;
  sounds: readonly SoundView[];
  plugins: PluginsView;
  onShow(): void;
  onStartRename(): void;
  onRenamed(): void;
  onRename: TrackListProps["onRename"];
  onSound: TrackListProps["onSound"];
  onGlide: TrackListProps["onGlide"];
  onOpenPlugin: TrackListProps["onOpenPlugin"];
}

type TrackNameProps = Pick<
  TrackHeadProps,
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
    >
      {track.name}
    </button>
  );
}

function TrackHead({ track, isProposed, sounds, plugins, onSound, onGlide, onOpenPlugin, ...naming }: TrackHeadProps) {
  return (
    <>
      <div className="track-head">
        <TrackName track={track} {...naming} />
        {isProposed && <ProposedMark track={track} />}
        <TrackSound track={track} sounds={sounds} plugins={plugins} onSound={onSound} />
      </div>
      <TrackPlugin track={track} plugins={plugins} onOpenPlugin={onOpenPlugin} />
      {playsOneNoteAtATime(track, sounds) && <GlideField track={track} onGlide={onGlide} />}
    </>
  );
}

function ProposedMark({ track }: Pick<TrackHeadProps, "track">) {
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

function TrackPlugin({ track, plugins, onOpenPlugin }: Pick<TrackHeadProps, "track" | "plugins" | "onOpenPlugin">) {
  if (track.plugin === null) return null;
  return (
    <div className="track-plugin-row">
      {pluginIsMissing(track, plugins) ? <MissingPlugin track={track} /> : <OpenPlugin track={track} onOpenPlugin={onOpenPlugin} />}
    </div>
  );
}

function MissingPlugin({ track }: Pick<TrackHeadProps, "track">) {
  return (
    <span
      className="track-plugin-missing"
      role="status"
      aria-label={`${track.name}: plugin missing`}
      title={`The plugin ${track.name} plays through is not installed or could not load, so ${track.name} is silent. Its settings are kept and come back once it loads.`}
    >
      Plugin missing
    </span>
  );
}

function OpenPlugin({ track, onOpenPlugin }: Pick<TrackHeadProps, "track" | "onOpenPlugin">) {
  return (
    <button
      type="button"
      className="quiet track-plugin"
      aria-label={`${track.name}: open plugin`}
      title={`Open the plugin ${track.name} plays through, in its own window. What you set there is saved with the project.`}
      onClick={clickGivingKeysBack(() => onOpenPlugin(track.id))}
    >
      Open plugin
    </button>
  );
}

type TrackSoundProps = Pick<TrackHeadProps, "track" | "sounds" | "plugins" | "onSound">;

function TrackSound({ track, sounds, plugins, onSound }: TrackSoundProps) {
  if (isAudioTrack(track)) return <AudioKind track={track} />;
  return <SoundPicker track={track} sounds={sounds} plugins={plugins} onSound={onSound} />;
}

const WHOLE_MS = /^\d+$/;
const GLIDE_STEP_MS = 10;

function GlideField({ track, onGlide }: Pick<TrackHeadProps, "track" | "onGlide">) {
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

function AudioKind({ track }: Pick<TrackHeadProps, "track">) {
  return (
    <span className="track-kind" title={`${track.name} is an audio track: it holds audio, not notes.`}>
      Audio
    </span>
  );
}

type SoundPickerProps = Pick<TrackHeadProps, "track" | "sounds" | "plugins" | "onSound">;

function SoundPicker({ track, sounds, plugins, onSound }: SoundPickerProps) {
  const line = pluginsLine(plugins);
  return (
    <select
      className="track-sound"
      aria-label={`${track.name}: sound`}
      title={`What ${track.name} plays its notes with: a built-in sound, or a plugin.`}
      value={valueOf(track)}
      onChange={choiceGivingKeysBack((value) => onSound(track, choiceOf(value)))}
    >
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
    </select>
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
  restVolume: number;
  playheadTick: Tick;
  onTrackSetting: TrackListProps["onTrackSetting"];
  sliders: TrackSliders;
}

function TrackMix({ track, restVolume, playheadTick, onTrackSetting, sliders }: TrackMixProps) {
  const volume = followed(track.volume, track.volumeCurve, playheadTick);
  const pan = followed(track.pan, track.panCurve, playheadTick);
  const send = followed(track.reverbSend, track.reverbSendCurve, playheadTick);
  const setBy = ({ byCurve }: Followed, setting: string) => (byCurve ? curveSetsIt(`${track.name}\u2019s ${setting}`) : undefined);
  return (
    <div className="track-mix" role="group" aria-label={`${track.name}: mix`}>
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
      <Fader
        name={`${track.name}: volume`}
        label="Vol"
        title={() => `${track.name}\u2019s volume: all the way up is as written. Option-click to put it back there.`}
        setBy={setBy(volume, "volume")}
        volume={volume.value}
        restVolume={restVolume}
        onVolume={(volume) => onTrackSetting(track.id, { type: "volume", volume })}
      />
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
  onStartRename(): void;
  onDelete(): void;
}

function RowTools({ name, several, onDuplicate, onStartRename, onDelete }: RowToolsProps) {
  return (
    <>
      <button
        type="button"
        className="quiet track-tool"
        aria-label={`Duplicate ${name}`}
        title={`Duplicate ${name}: a copy with the same notes, straight after it. \u2318Z takes it away.`}
        onClick={onSingleClick(onDuplicate)}
      >
        ⧉
      </button>
      <button
        type="button"
        className="quiet track-tool"
        aria-label={`Rename ${name}`}
        title={`Rename ${name}`}
        onClick={onStartRename}
      >
        ✎
      </button>
      <button
        type="button"
        className="quiet track-tool"
        aria-label={`Delete ${name}`}
        title={deleteTitle(name, several)}
        disabled={!several}
        onClick={onSingleClick(onDelete)}
      >
        ✕
      </button>
    </>
  );
}

interface TrackRowProps
  extends Pick<
      TrackListProps,
      "restVolume" | "playheadTick" | "sounds" | "plugins" | "onRename" | "onSound" | "onGlide" | "onOpenPlugin" | "onTrackSetting" | "sliders" | "lengthTicks" | "ticksPerBar" | "selectedClip" | "onShowClip"
    >,
    Pick<TrackHeadProps, "track" | "isShown" | "isProposed" | "isRenaming" | "onStartRename" | "onRenamed"> {
  several: boolean;
  allShown: boolean;
  onShow(trackId: number): void;
  onDuplicate(trackId: number): void;
  onDelete(trackId: number): void;
}

function TrackRow({
  track,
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
  ...head
}: TrackRowProps) {
  return (
    <li className="track-row">
      <TrackHead
        {...head}
        track={track}
        isRenaming={isRenaming}
        onShow={() => onShow(track.id)}
        onStartRename={onStartRename}
      />
      <ClipsOverview
        track={track}
        lengthTicks={lengthTicks}
        ticksPerBar={ticksPerBar}
        selectedClip={selectedClip}
        onShowClip={(clip) => onShowClip(track.id, clip)}
      />
      <TrackMix track={track} restVolume={restVolume} playheadTick={playheadTick} onTrackSetting={onTrackSetting} sliders={sliders} />
      <div className="track-tools">
        {several && <BehindSwitches track={track} allShown={allShown} onTrackSetting={onTrackSetting} />}
        {!isRenaming && (
          <RowTools
            name={track.name}
            several={several}
            onDuplicate={() => onDuplicate(track.id)}
            onStartRename={onStartRename}
            onDelete={() => onDelete(track.id)}
          />
        )}
      </div>
    </li>
  );
}

export function TrackList({
  tracks,
  shown,
  othersShown,
  restVolume,
  playheadTick,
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
  onDelete,
  onTrackSetting,
  onOthersShown,
  master,
  reverb,
  sliders,
}: TrackListProps) {
  const [renaming, setRenaming] = useState<number | null>(null);
  const several = tracks.length > 1;
  return (
    <nav className="track-list" aria-label="Tracks">
      {several && (
        <Switch
          label="Show other tracks"
          on={othersShown}
          title={allTracksTitle(othersShown)}
          onFlip={() => onOthersShown(!othersShown)}
        />
      )}
      <ul className="track-rows">
        {tracks.map((track) => (
          <TrackRow
            key={track.id}
            track={track}
            isShown={track.id === shown}
            isProposed={proposed.includes(track.id)}
            isRenaming={renaming === track.id}
            several={several}
            allShown={othersShown}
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
