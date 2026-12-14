import { useRef, useState } from "react";

import {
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
import { clickGivingKeysBack, choiceGivingKeysBack } from "./givingKeysBack";
import { NameBox, renamedUnlessKept } from "./NameBox";
import { EffectsList, EffectsMenu, type EffectActions } from "./TrackEffects";
import { PluginByName, TrackPlugin } from "./TrackPlugin";
import { EditSound, SoundByName } from "./TrackSoundButtons";
import { RESCAN_PLUGINS, choiceOf, editsSoundSettings, isAnotherChoice, showsChange, soundLineOf, pluginOptions, pluginValue, pluginsLine, soundValue, valueOf, type SoundChoice } from "./soundMenu";
import { anyWayFrom, usePointerDrag } from "./pianoRoll/pointerDrag";
import { TrackMenu, type TrackMenuAt } from "./TrackMenu";
import { AUDIO_TRACK } from "./trackMenuBar";
import { ON_OTHERS_WORDS, OTHERS_HERE_WORDS, onOthersTitle, othersHereTitle, withOverruledNote } from "./notesBehindWords";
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
  onShow(trackId: number): void;
  onAdd(sound: Sound): void;
  onRename(trackId: number, name: string): Promise<boolean>;
  onDuplicate(trackId: number): void;
  onMove(trackId: number, place: number): Promise<unknown>;
  onSound(track: TrackView, choice: SoundChoice): void;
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

const isSpaceTap = (event: React.KeyboardEvent) => event.key === " " && !event.repeat;

interface SwitchProps {
  label: string;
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

function Switch({ label, fullName, on, title, overruled = false, onFlip }: SwitchProps) {
  return (
    <button
      type="button"
      className={overruled ? "quiet track-switch is-overruled" : "quiet track-switch"}
      aria-pressed={on}
      aria-label={fullName}
      title={withOverruledNote(title, overruled)}
      onClick={clickGivingKeysBack(onFlip)}
      onKeyDown={flipsOnASpaceTap(onFlip)}
    >
      {label}
    </button>
  );
}

const NOTHING_CHOSEN = "";

const MENU_HINT = " Right-click, Control-click or press Shift-F10 for Duplicate, Delete and more.";

const MOVE_HINT = " Drag it, or press \u2325\u2191 or \u2325\u2193, to move it up or down the tracks.";

const showTitle = (name: string, isShown: boolean, movable: boolean) =>
  `${isShown ? `${name} is showing in the editor` : `Show ${name} in the editor`}. Double-click or press F2 to rename it.${movable ? MOVE_HINT : ""}${MENU_HINT}`;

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

const clipsShownTitle = (clipsShown: boolean) =>
  clipsShown
    ? "The song map above the piano roll shows every track\u2019s clips across the whole song; a click on a clip shows that track there. Click to hide it."
    : "Click to show the song map above the piano roll: every track\u2019s clips across the whole song, the cycle and the playhead.";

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
      aria-keyshortcuts={`${nameKeysOf(movable)} ${MENU_KEYS}`}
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

type TrackNameLineProps = TrackNameProps & Pick<TrackBlockProps, "isProposed" | "onGrab"> & { onTrackSetting: TrackListProps["onTrackSetting"] };

function TrackNameLine({ isProposed, onGrab, onTrackSetting, ...naming }: TrackNameLineProps) {
  return (
    <div className="track-head" onMouseDown={naming.isRenaming ? undefined : onGrab}>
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
  "track" | "sounds" | "plugins" | "soundMenus" | "onSound" | "onOpenPlugin" | "onOpenSound" | "effectActions"
>;

function TrackSoundLines({ track, sounds, plugins, soundMenus, onSound, onOpenPlugin, onOpenSound, effectActions }: TrackSoundLinesProps) {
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
}

function TrackMix({ track, heard, restVolume, playheadTick, onTrackSetting }: TrackMixProps) {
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
    </div>
  );
}

type TrackToolsLineProps = MixControlProps & { trackHeads: TrackHeads };

const showsToolsLine = ({ pan, send }: TrackHeads) => pan || send;

function TrackToolsLine({ track, playheadTick, sliders, trackHeads }: TrackToolsLineProps) {
  return (
    <div className="track-tools">
      {trackHeads.pan && <PanControl track={track} playheadTick={playheadTick} sliders={sliders} />}
      {trackHeads.send && <SendControl track={track} playheadTick={playheadTick} sliders={sliders} />}
    </div>
  );
}

const showsBehindSwitches = ({ folded }: TrackView, { notesBehind }: TrackHeads, several: boolean) => !folded && several && notesBehind;

interface BehindSwitchesProps {
  track: TrackView;
  overruled: boolean;
  onTrackSetting: TrackListProps["onTrackSetting"];
}

function BehindSwitches({ track, overruled, onTrackSetting }: BehindSwitchesProps) {
  return (
    <div className="track-behind" role="group" aria-label={`${track.name}: other tracks\u2019 notes`}>
      <span className="track-behind-caption" aria-hidden="true">Notes</span>
      <Switch
        label="On others"
        fullName={ON_OTHERS_WORDS}
        on={track.shownOnOthers}
        overruled={overruled}
        title={onOthersTitle(track, "Click")}
        onFlip={() => onTrackSetting(track.id, { type: "shownOnOthers", on: !track.shownOnOthers })}
      />
      <Switch
        label="Others here"
        fullName={OTHERS_HERE_WORDS}
        on={track.showsOthers}
        overruled={overruled}
        title={othersHereTitle(track, "Click")}
        onFlip={() => onTrackSetting(track.id, { type: "showsOthers", on: !track.showsOthers })}
      />
    </div>
  );
}

const MENU_KEY = "ContextMenu";
const MENU_KEYS = "Shift+F10 ContextMenu";

const asksForMenu = (event: React.KeyboardEvent) =>
  event.key === MENU_KEY || (event.key === "F10" && event.shiftKey && !event.metaKey && !event.ctrlKey && !event.altKey);

const menuUnder = (element: Element | null): TrackMenuAt => {
  const { left, bottom } = element?.getBoundingClientRect() ?? { left: 0, bottom: 0 };
  return { x: left, y: bottom };
};

interface TrackRowProps
  extends Pick<
      TrackListProps,
      "restVolume" | "playheadTick" | "sounds" | "plugins" | "onRename" | "onSound" | "onOpenPlugin" | "onOpenSound" | "effectActions" | "onTrackSetting" | "sliders" | "soundMenus" | "trackHeads"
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
  trackHeads,
  isShown,
  isProposed,
  onRenamed,
  onRename,
  ...sounding
}: TrackRowProps) {
  const { folded } = track;
  const menu = useTrackMenu(isRenaming);
  return (
    <li className={rowClass(folded, isMoving, dropLine)} onContextMenu={menu.openAtPointer} onKeyDown={menu.openFromKeys}>
      <FoldArrow track={track} onFold={() => onTrackSetting(track.id, { type: "folded", on: !folded })} />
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
        onTrackSetting={onTrackSetting}
      />
      {!folded && <TrackSoundLines track={track} {...sounding} />}
      <TrackMix track={track} heard={heard} restVolume={restVolume} playheadTick={playheadTick} onTrackSetting={onTrackSetting} />
      {!folded && showsToolsLine(trackHeads) && <TrackToolsLine track={track} playheadTick={playheadTick} sliders={sliders} trackHeads={trackHeads} />}
      {showsBehindSwitches(track, trackHeads, several) && <BehindSwitches track={track} overruled={!allShown} onTrackSetting={onTrackSetting} />}
      {menu.at && (
        <TrackMenu
          track={track}
          at={menu.at}
          several={several}
          overruled={!allShown}
          onDuplicate={() => onDuplicate(track.id)}
          onDelete={() => onDelete(track.id)}
          onTrackSetting={(setting) => void onTrackSetting(track.id, setting)}
          onClose={menu.close}
        />
      )}
    </li>
  );
}

function useTrackMenu(isRenaming: boolean) {
  const [at, setAt] = useState<TrackMenuAt | null>(null);
  const opener = useRef<HTMLElement | null>(null);
  return {
    at,
    openAtPointer(event: React.MouseEvent<HTMLLIElement>) {
      if (isRenaming) return;
      event.preventDefault();
      opener.current = null;
      setAt({ x: event.clientX, y: event.clientY });
    },
    openFromKeys(event: React.KeyboardEvent<HTMLLIElement>) {
      if (isRenaming || !asksForMenu(event)) return;
      event.preventDefault();
      event.stopPropagation();
      opener.current = event.target as HTMLElement;
      setAt(menuUnder(event.currentTarget.querySelector("button.track")));
    },
    close() {
      setAt(null);
      opener.current?.focus();
    },
  };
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
    if (event.button !== 0 || event.ctrlKey || tracks.length < 2) return;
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
  onShow,
  onAdd,
  onRename,
  onDuplicate,
  onMove,
  onSound,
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
        <Switch label="Song map" on={clipsShown} title={clipsShownTitle(clipsShown)} onFlip={() => onClipsShown(!clipsShown)} />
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
            soundMenus={soundMenus}
            trackHeads={trackHeads}
            restVolume={restVolume}
            playheadTick={playheadTick}
            sounds={sounds}
            plugins={plugins}
            onShow={onShow}
            onRename={onRename}
            onDuplicate={onDuplicate}
            onSound={onSound}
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
        <option value={AUDIO_TRACK.id}>{AUDIO_TRACK.name}</option>
      </select>
      <div className="bus-rows">
        <ReverbRow {...reverb} />
        <MasterRow {...master} />
      </div>
    </nav>
  );
}
