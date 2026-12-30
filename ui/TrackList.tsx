import { memo, useCallback, useRef, useState } from "react";

import {
  isAudioTrack,
  type LevelView,
  type MasterSideView,
  type PluginsView,
  type Sound,
  type SoundView,
  type Tick,
  type TrackSetting,
  type TrackView,
} from "./bridge";
import { MasterRow, type MasterRowProps } from "./MasterRow";
import { ScrollEdges } from "./ScrollEdges";
import type { TrackHeads } from "./trackHeads";
import type { TrackSliders } from "./trackSliders";
import { clickGivingKeysBack, choiceGivingKeysBack } from "./givingKeysBack";
import { NameBox, renamedUnlessKept } from "./NameBox";
import { EffectsList, EffectsMenu, chainActionsOf, type EffectActions, type StripEffects } from "./TrackEffects";
import { trackChainOf, trackStrip } from "./effectsMenu";
import { PluginByName, TrackPlugin } from "./TrackPlugin";
import { EditSound, SoundByName } from "./TrackSoundButtons";
import { RESCAN_PLUGINS, choiceOf, editsSoundSettings, isAnotherChoice, showsChange, soundLineOf, pluginName, pluginOptions, pluginValue, pluginsLine, soundValue, valueOf, type SoundChoice } from "./soundMenu";
import { anyWayFrom, usePointerDrag } from "./pianoRoll/pointerDrag";
import { MENU_KEYS } from "./menuKeys";
import { useMenuOpener } from "./MenuPanel";
import { TrackMenu } from "./TrackMenu";
import { trackColourStyle, type TrackColour } from "./trackColours";
import { soundsToAdd } from "./trackMenuBar";
import { howClicked, SELECT_HINT, type SelectHow } from "./trackSelection";
import { exportTrackWords } from "./singers";
import { ON_OTHERS_WORDS, OTHERS_HERE_WORDS, onOthersTitle, othersHereTitle } from "./notesBehindWords";
import { KeepAiOutSwitch } from "./keepAiOut";
import { MuteAndSolo, PanControl, Switch, TrackMix, flipsOnASpaceTap, type MixControlProps } from "./trackMixControls";
import { useSteady } from "./useSteady";
import { dropLineAt, gapUnder, oneStepFrom, placeForGap, type DropLine, type Step, type TrackMove } from "./trackOrder";

export interface TrackListProps {
  tracks: readonly TrackView[];
  shown: number | null;
  selected: readonly number[];
  othersShown: boolean;
  clipsShown: boolean;
  soundMenus: boolean;
  trackHeads: TrackHeads;
  restVolume: number;
  playheadTick: Tick;
  levels: readonly LevelView[];
  masterLevel: readonly MasterSideView[];
  proposed: readonly number[];
  sounds: readonly SoundView[];
  plugins: PluginsView;
  onPick(trackId: number, how: SelectHow): void;
  onAdd(sound: Sound): void;
  onRename(trackId: number, name: string): Promise<boolean>;
  onDuplicate(trackId: number): void;
  onColour(trackId: number, colour: TrackColour): void;
  onKeepAiOut(trackId: number, locked: boolean): void;
  onMove(trackId: number, place: number): Promise<unknown>;
  onSound(track: TrackView, choice: SoundChoice): void;
  onOpenPlugin(trackId: number): void;
  onRestartPlugin(trackId: number): void;
  onOpenSound(trackId: number): void;
  effectActions: EffectActions;
  onDelete(trackId: number): void;
  onExport(trackId: number): void;
  onBounce(trackId: number): void;
  onTrackSetting(trackId: number, setting: TrackSetting): Promise<void>;
  onOthersShown(othersShown: boolean): void;
  onClipsShown(clipsShown: boolean): void;
  onSoundMenus(soundMenus: boolean): void;
  master: MasterRowProps;
  masterEffects: StripEffects;
  sliders: TrackSliders;
}

const NOTHING_CHOSEN = "";

const MENU_HINT = " Right-click, Control-click or press Shift-F10 for Duplicate, Delete and more.";

const MOVE_HINT = " Drag it, or press \u2325\u2191 or \u2325\u2193, to move it up or down the tracks.";

const shownWords = (name: string, isShown: boolean, isSelected: boolean) =>
  isShown ? `${name} is showing in the editor` : isSelected ? `${name} is selected` : `Show ${name} in the editor`;

const showTitle = (name: string, isShown: boolean, isSelected: boolean, amongOthers: boolean) =>
  `${shownWords(name, isShown, isSelected)}. Double-click or press F2 to rename it.${amongOthers ? `${MOVE_HINT} ${SELECT_HINT}` : ""}${MENU_HINT}`;

const nameClass = (isShown: boolean, isSelected: boolean) => ["track", isShown && "is-shown", isSelected && "is-selected"].filter(Boolean).join(" ");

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
  isSelected: boolean;
  isProposed: boolean;
  isRenaming: boolean;
  movable: boolean;
  sounds: readonly SoundView[];
  plugins: PluginsView;
  soundMenus: boolean;
  onPick(how: SelectHow): void;
  onStep(step: Step): void;
  onGrab(event: React.MouseEvent): void;
  onStartRename(): void;
  onRenamed(): void;
  onRename: TrackListProps["onRename"];
  onSound: TrackListProps["onSound"];
  onOpenPlugin: TrackListProps["onOpenPlugin"];
  onRestartPlugin: TrackListProps["onRestartPlugin"];
  onOpenSound: TrackListProps["onOpenSound"];
  effectActions: EffectActions;
}

type TrackNameProps = Pick<
  TrackBlockProps,
  "track" | "isShown" | "isSelected" | "isRenaming" | "movable" | "onPick" | "onStep" | "onStartRename" | "onRenamed" | "onRename"
>;

function TrackName({ track, isShown, isSelected, isRenaming, movable, onPick, onStep, onStartRename, onRenamed, onRename }: TrackNameProps) {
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
      className={nameClass(isShown, isSelected)}
      data-track-id={track.id}
      aria-current={isShown ? "true" : undefined}
      title={showTitle(track.name, isShown, isSelected, movable)}
      onClick={(event) => clickGivingKeysBack(() => onPick(howClicked(event)))(event)}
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

type TrackNameLineProps = TrackNameProps & Pick<TrackBlockProps, "isProposed" | "onGrab"> & { onTrackSetting: TrackListProps["onTrackSetting"]; onKeepAiOut(locked: boolean): void };

function TrackNameLine({ isProposed, onGrab, onTrackSetting, onKeepAiOut, ...naming }: TrackNameLineProps) {
  return (
    <div className="track-head" onMouseDown={naming.isRenaming ? undefined : onGrab}>
      <TrackName {...naming} />
      {isProposed && <ProposedMark track={naming.track} />}
      <MuteAndSolo track={naming.track} onTrackSetting={onTrackSetting} />
      <KeepAiOutSwitch track={naming.track} onFlip={onKeepAiOut} />
    </div>
  );
}

type TrackSoundLinesProps = Pick<
  TrackBlockProps,
  "track" | "sounds" | "plugins" | "soundMenus" | "onSound" | "onOpenPlugin" | "onRestartPlugin" | "onOpenSound" | "effectActions"
>;

function TrackSoundLines({ track, sounds, plugins, soundMenus, onSound, onOpenPlugin, onRestartPlugin, onOpenSound, effectActions }: TrackSoundLinesProps) {
  const actions = chainActionsOf(trackStrip(track), effectActions);
  return (
    <>
      <div className="track-menus">
        <TrackSound track={track} sounds={sounds} plugins={plugins} soundMenus={soundMenus} onSound={onSound} onOpenPlugin={onOpenPlugin} onRestartPlugin={onRestartPlugin} onOpenSound={onOpenSound} />
        {showsChange(soundLineOf(track, soundMenus)) && <ChangeSound track={track} sounds={sounds} plugins={plugins} onSound={onSound} />}
        <EffectsMenu name={track.name} plugins={plugins} onEffect={actions.onEffect} />
      </div>
      {soundMenus && <TrackPlugin track={track} plugins={plugins} onOpenPlugin={onOpenPlugin} onRestartPlugin={onRestartPlugin} />}
      {soundMenus && editsSoundSettings(track) && <EditSound track={track} sounds={sounds} onOpenSound={onOpenSound} />}
      <EffectsList chain={trackChainOf(track, plugins)} actions={actions} />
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

type TrackSoundProps = Pick<TrackBlockProps, "track" | "sounds" | "plugins" | "soundMenus" | "onSound" | "onOpenPlugin" | "onRestartPlugin" | "onOpenSound">;

function TrackSound({ track, sounds, plugins, soundMenus, onSound, onOpenPlugin, onRestartPlugin, onOpenSound }: TrackSoundProps) {
  switch (soundLineOf(track, soundMenus)) {
    case "audio":
      return <AudioKind track={track} />;
    case "menu":
      return <SoundPicker track={track} sounds={sounds} plugins={plugins} onSound={onSound} />;
    case "pluginName":
      return <PluginByName track={track} plugins={plugins} onOpenPlugin={onOpenPlugin} onRestartPlugin={onRestartPlugin} />;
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

type TrackToolsLineProps = MixControlProps & { trackHeads: TrackHeads };

const showsToolsLine = ({ pan }: TrackHeads) => pan;

function TrackToolsLine({ track, playheadTick, sliders, trackHeads }: TrackToolsLineProps) {
  return (
    <div className="track-tools">
      {trackHeads.pan && <PanControl track={track} playheadTick={playheadTick} sliders={sliders} />}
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

interface TrackRowProps
  extends Pick<
      TrackListProps,
      "restVolume" | "playheadTick" | "sounds" | "plugins" | "onRename" | "onSound" | "onOpenPlugin" | "onRestartPlugin" | "onOpenSound" | "effectActions" | "onTrackSetting" | "sliders" | "soundMenus" | "trackHeads"
    >,
    Pick<TrackBlockProps, "track" | "isShown" | "isSelected" | "isProposed" | "isRenaming" | "onRenamed"> {
  heard: LevelView | undefined;
  onStep(trackId: number, step: Step): void;
  onGrab(trackId: number, event: React.MouseEvent): void;
  onStartRename(trackId: number): void;
  isMoving: boolean;
  dropLine: DropLine;
  several: boolean;
  allShown: boolean;
  onPick(trackId: number, how: SelectHow): void;
  onDuplicate(trackId: number): void;
  onColour(trackId: number, colour: TrackColour): void;
  onKeepAiOut(trackId: number, locked: boolean): void;
  onDelete(trackId: number): void;
  onExport(trackId: number): void;
  onBounce(trackId: number): void;
}

const rowClass = ({ folded, muted }: TrackView, isMoving: boolean, dropLine: DropLine) =>
  ["track-row", folded && "is-folded", muted && "is-muted", isMoving && "is-moving", dropLine && `drops-${dropLine}`].filter(Boolean).join(" ");

const TrackRow = memo(function TrackRow({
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
  onPick,
  onDuplicate,
  onColour,
  onKeepAiOut,
  onDelete,
  onExport,
  onBounce,
  onStartRename,
  onTrackSetting,
  sliders,
  trackHeads,
  isShown,
  isSelected,
  isProposed,
  onRenamed,
  onRename,
  ...sounding
}: TrackRowProps) {
  const { folded } = track;
  const menu = useMenuOpener(isRenaming, "button.track");
  return (
    <li className={rowClass(track, isMoving, dropLine)} style={trackColourStyle(track.colour)} onContextMenu={menu.openAtPointer} onKeyDown={menu.openFromKeys}>
      <FoldArrow track={track} onFold={() => onTrackSetting(track.id, { type: "folded", on: !folded })} />
      <TrackNameLine
        track={track}
        isShown={isShown}
        isSelected={isSelected}
        isProposed={isProposed}
        isRenaming={isRenaming}
        movable={several}
        onPick={(how) => onPick(track.id, how)}
        onStep={(way) => onStep(track.id, way)}
        onGrab={(event) => onGrab(track.id, event)}
        onStartRename={() => onStartRename(track.id)}
        onRenamed={onRenamed}
        onRename={onRename}
        onTrackSetting={onTrackSetting}
        onKeepAiOut={(locked) => onKeepAiOut(track.id, locked)}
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
          exportWords={isAudioTrack(track) ? null : exportTrackWords(pluginName(track, sounding.plugins))}
          onExport={() => onExport(track.id)}
          onBounce={() => onBounce(track.id)}
          onTrackSetting={(setting) => void onTrackSetting(track.id, setting)}
          onColour={(colour) => onColour(track.id, colour)}
          onKeepAiOut={() => onKeepAiOut(track.id, !track.locked)}
          onClose={menu.close}
        />
      )}
    </li>
  );
});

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

  const placeOf = (trackId: number) => tracks.findIndex((track) => track.id === trackId);

  function grab(trackId: number, event: React.MouseEvent) {
    if (event.button !== 0 || event.ctrlKey || tracks.length < 2) return;
    const middles = rowMiddles(rows.current);
    const from = placeOf(trackId);
    followPointer(anyWayFrom(event.clientX, event.clientY), {
      onDrag: (pointer) => setMoving({ from, gap: gapUnder(pointer.clientY, middles) }),
      onDrop(pointer) {
        const place = placeForGap(gapUnder(pointer.clientY, middles), from);
        if (place !== null) void onMove(trackId, place);
      },
      onEnd: () => setMoving(null),
    });
  }

  async function step(trackId: number, way: Step) {
    const place = oneStepFrom(placeOf(trackId), way, tracks.length);
    if (place === null) return;
    await onMove(trackId, place);
    nameButtonOf(rows.current, trackId)?.focus();
  }

  return { rows, moving, grab, step };
}

export function TrackList({
  tracks,
  shown,
  selected,
  othersShown,
  clipsShown,
  soundMenus,
  trackHeads,
  restVolume,
  playheadTick,
  levels,
  masterLevel,
  proposed,
  sounds,
  plugins,
  onPick,
  onAdd,
  onRename,
  onDuplicate,
  onColour,
  onKeepAiOut,
  onMove,
  onSound,
  onOpenPlugin,
  onRestartPlugin,
  onOpenSound,
  effectActions,
  onDelete,
  onExport,
  onBounce,
  onTrackSetting,
  onOthersShown,
  onClipsShown,
  onSoundMenus,
  master,
  masterEffects,
  sliders,
}: TrackListProps) {
  const [renaming, setRenaming] = useState<number | null>(null);
  const stopRenaming = useCallback(() => setRenaming(null), []);
  const several = tracks.length > 1;
  const moves = useTrackMoves(tracks, onMove);
  const { rows, moving } = moves;
  const steady = {
    step: useSteady(moves.step),
    grab: useSteady(moves.grab),
    onPick: useSteady(onPick),
    onRename: useSteady(onRename),
    onDuplicate: useSteady(onDuplicate),
    onColour: useSteady(onColour),
    onKeepAiOut: useSteady(onKeepAiOut),
    onSound: useSteady(onSound),
    onOpenPlugin: useSteady(onOpenPlugin),
    onRestartPlugin: useSteady(onRestartPlugin),
    onOpenSound: useSteady(onOpenSound),
    onDelete: useSteady(onDelete),
    onExport: useSteady(onExport),
    onBounce: useSteady(onBounce),
    onTrackSetting: useSteady(onTrackSetting),
  };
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
      <ScrollEdges axis="y" className="track-rows-frame" label="Track rows">
        <ul className="track-rows" ref={rows}>
          {tracks.map((track, index) => (
            <TrackRow
              key={track.id}
              track={track}
              isMoving={moving?.from === index}
              dropLine={dropLineAt(index, moving, tracks.length)}
              onStep={steady.step}
              onGrab={steady.grab}
              heard={levels.find((level) => level.track === track.id)}
              isShown={track.id === shown}
              isSelected={selected.includes(track.id)}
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
              onPick={steady.onPick}
              onRename={steady.onRename}
              onDuplicate={steady.onDuplicate}
              onColour={steady.onColour}
              onKeepAiOut={steady.onKeepAiOut}
              onSound={steady.onSound}
              onOpenPlugin={steady.onOpenPlugin}
              onRestartPlugin={steady.onRestartPlugin}
              onOpenSound={steady.onOpenSound}
              effectActions={effectActions}
              onDelete={steady.onDelete}
              onExport={steady.onExport}
              onBounce={steady.onBounce}
              onTrackSetting={steady.onTrackSetting}
              sliders={sliders}
              onStartRename={setRenaming}
              onRenamed={stopRenaming}
            />
          ))}
        </ul>
      </ScrollEdges>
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
        {soundsToAdd(sounds).map((sound) => (
          <option key={sound.id} value={sound.id}>
            {sound.name}
          </option>
        ))}
      </select>
      <div className="bus-rows">
        <MasterRow {...master} heard={masterLevel} plugins={plugins} effects={masterEffects} />
      </div>
    </nav>
  );
}
