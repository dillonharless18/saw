// The project's tracks, down the left of the editor: which there are, which
// one is showing, a way to add one, and which tracks' notes are drawn behind
// the one being edited.

import { useRef, useState } from "react";

import type { Sound, SoundView, TrackSetting, TrackView } from "./bridge";
import { Fader } from "./Fader";

export interface TrackListProps {
  tracks: readonly TrackView[];
  /** The id of the track showing in the editor. */
  shown: number | null;
  /** Whether any track's notes are drawn behind another's at all. */
  othersShown: boolean;
  /** Where a track's volume rests, 0 to 1. */
  restVolume: number;
  /** The ids of the tracks the open proposal would change: each is marked. Empty when none is open. */
  proposed: readonly number[];
  /** Every sound a track can have, in the order to offer them. */
  sounds: readonly SoundView[];
  /** Show this track in the editor. */
  onShow(trackId: number): void;
  /** Add a track that plays `sound`. */
  onAdd(sound: Sound): void;
  /** Call this track `name`. The core decides whether it can be: resolves to whether it could. */
  onRename(trackId: number, name: string): Promise<boolean>;
  /** Copy this track, notes and all, as a new track straight after it. */
  onDuplicate(trackId: number): void;
  /** Play this track's notes with `sound`. The core decides whether it can be. */
  onSound(trackId: number, sound: Sound): void;
  /** Take this track away, with its notes. */
  onDelete(trackId: number): void;
  /** Give this track a setting of how it is heard or shown. Saved with the project; not an undo step. */
  onTrackSetting(trackId: number, setting: TrackSetting): Promise<void>;
  /** Set whether any track's notes are drawn behind another's. */
  onOthersShown(othersShown: boolean): void;
}

/**
 * Do `action` on a click. A click with the pointer gives the keyboard back
 * to the app (left on a button, the app's keys would go to the button); one
 * made from the keyboard leaves it where it is, so the next key carries on
 * from there.
 */
const onClick = (action: () => void) => (event: React.MouseEvent<HTMLButtonElement>) => {
  if (event.detail > 0) event.currentTarget.blur();
  action();
};

interface SwitchProps {
  /** What it says, which is also its name. */
  label: string;
  /** Whose switch it is, said before the label in its name; none for the one for all tracks. */
  owner?: string;
  /** Its name in full, where the label is too short to be one ("M"). */
  name?: string;
  on: boolean;
  /** What it does now, and what a click would do. */
  title: string;
  /** Whether the switch for all tracks is off, so that this one has no effect for now. */
  overruled?: boolean;
  onFlip(): void;
}

/** An on/off switch in the track list. */
function Switch({ label, owner, name, on, title, overruled = false, onFlip }: SwitchProps) {
  return (
    <button
      type="button"
      className={overruled ? "quiet track-switch is-overruled" : "quiet track-switch"}
      aria-pressed={on}
      aria-label={name ?? (owner ? `${owner}: ${label.toLowerCase()}` : undefined)}
      title={overruled ? `${title} (No effect while \u201cShow other tracks\u201d is off.)` : title}
      onClick={onClick(onFlip)}
      onKeyDown={(event) => {
        // Space flips a switch that has the keyboard; everywhere else in the app it plays and stops.
        if (event.key !== " " || event.repeat) return;
        event.preventDefault();
        event.stopPropagation();
        onFlip();
      }}
    >
      {label}
    </button>
  );
}

/** The Add track menu's value while nothing is being chosen: it is a list of things to do, not a setting. */
const NOTHING_CHOSEN = "";

/**
 * Do `action` with what was chosen from a menu, and give the keyboard back:
 * left on the menu, the app's letter keys would pick from it.
 */
const onChoice = (action: (chosen: string) => void) => (event: React.ChangeEvent<HTMLSelectElement>) => {
  event.target.blur();
  action(event.target.value);
};

interface NameBoxProps {
  /** The name the track has. */
  name: string;
  /**
   * The typing is over: `name` is what to call the track, or null to leave
   * it as it was. Resolves to whether the box is finished with: false if the
   * name was refused, and the box stays open to put it right.
   */
  onDone(name: string | null): Promise<boolean>;
}

/** A track's name, open for typing. Enter or leaving the box keeps what was typed; Escape leaves the name as it was. */
function NameBox({ name, onDone }: NameBoxProps) {
  const [draft, setDraft] = useState(name);
  const box = useRef<HTMLInputElement>(null);
  // The typing is over once: Enter or Escape may be followed by the box losing the keyboard as it goes.
  const over = useRef(false);
  const finish = async (kept: string | null) => {
    if (over.current) return;
    over.current = true;
    if (await onDone(kept)) return;
    // Refused: what was typed is still here, with the keyboard, to be put right or given up with Escape.
    over.current = false;
    box.current?.focus();
  };
  return (
    <input
      ref={box}
      className="track-name-box"
      aria-label="Track name"
      autoFocus
      onFocus={(event) => event.currentTarget.select()}
      value={draft}
      onChange={(event) => setDraft(event.target.value)}
      // Leaving the box keeps the name, as Enter does.
      onBlur={() => finish(draft)}
      onKeyDown={(event) => {
        // Enter that only settles on a character being composed (Japanese, Chinese, Korean) is not the end of the name.
        if (event.nativeEvent.isComposing || event.keyCode === COMPOSING) return;
        if (event.key === "Enter") finish(draft);
        else if (event.key === "Escape") finish(null);
      }}
    />
  );
}

/** The key code a key press carries while a character is being composed. */
const COMPOSING = 229;

const onSingleClick = (action: () => void) => (event: React.MouseEvent<HTMLButtonElement>) => {
  if (event.detail > 1) return;
  onClick(action)(event);
};

const isSameName = (typed: string, name: string) => typed.trim() === name;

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
  onShow(): void;
  onStartRename(): void;
  onRenamed(): void;
  onRename: TrackListProps["onRename"];
  onSound: TrackListProps["onSound"];
}

function TrackHead({
  track,
  isShown,
  isProposed,
  isRenaming,
  sounds,
  onShow,
  onStartRename,
  onRenamed,
  onRename,
  onSound,
}: TrackHeadProps) {
  return (
    <div className="track-head">
      {isRenaming ? (
        <NameBox
          name={track.name}
          onDone={async (typed) => {
            const kept = typed === null || isSameName(typed, track.name) || (await onRename(track.id, typed));
            if (kept) onRenamed();
            return kept;
          }}
        />
      ) : (
        <button
          type="button"
          className={isShown ? "track is-shown" : "track"}
          aria-current={isShown ? "true" : undefined}
          title={showTitle(track.name, isShown)}
          onClick={onClick(onShow)}
          onDoubleClick={onStartRename}
        >
          {track.name}
        </button>
      )}
      {isProposed && (
        <span
          className="track-proposed"
          role="img"
          aria-label={`${track.name}: the open proposal changes this track`}
          title="The open proposal changes this track."
        >
          ●
        </span>
      )}
      <select
        className="track-sound"
        aria-label={`${track.name}: sound`}
        title={`What ${track.name} plays its notes with.`}
        value={track.sound}
        onChange={onChoice((sound) => onSound(track.id, sound))}
      >
        {sounds.map((sound) => (
          <option key={sound.id} value={sound.id}>
            {sound.name}
          </option>
        ))}
      </select>
    </div>
  );
}

interface TrackMixProps {
  track: TrackView;
  restVolume: number;
  onTrackSetting: TrackListProps["onTrackSetting"];
}

function TrackMix({ track, restVolume, onTrackSetting }: TrackMixProps) {
  return (
    <div className="track-mix" role="group" aria-label={`${track.name}: mix`}>
      <Switch
        label="M"
        name={`${track.name}: mute`}
        on={track.muted}
        title={muteTitle(track)}
        onFlip={() => onTrackSetting(track.id, { type: "muted", on: !track.muted })}
      />
      <Switch
        label="S"
        name={`${track.name}: solo`}
        on={track.soloed}
        title={soloTitle(track)}
        onFlip={() => onTrackSetting(track.id, { type: "soloed", on: !track.soloed })}
      />
      <Fader
        name={`${track.name}: volume`}
        title={`${track.name}\u2019s volume: all the way up is as written. Option-click to put it back there.`}
        volume={track.volume}
        restVolume={restVolume}
        onVolume={(volume) => onTrackSetting(track.id, { type: "volume", volume })}
      />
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
  extends Pick<TrackListProps, "restVolume" | "sounds" | "onRename" | "onSound" | "onTrackSetting">,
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
  onShow,
  onDuplicate,
  onDelete,
  onStartRename,
  onTrackSetting,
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
      <TrackMix track={track} restVolume={restVolume} onTrackSetting={onTrackSetting} />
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
  proposed,
  sounds,
  onShow,
  onAdd,
  onRename,
  onDuplicate,
  onSound,
  onDelete,
  onTrackSetting,
  onOthersShown,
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
            sounds={sounds}
            onShow={onShow}
            onRename={onRename}
            onDuplicate={onDuplicate}
            onSound={onSound}
            onDelete={onDelete}
            onTrackSetting={onTrackSetting}
            onStartRename={() => setRenaming(track.id)}
            onRenamed={() => setRenaming(null)}
          />
        ))}
      </ul>
      <select
        className="track-add"
        aria-label="Add track"
        title="Add a track that plays the sound you choose."
        value={NOTHING_CHOSEN}
        onChange={onChoice(onAdd)}
      >
        <option value={NOTHING_CHOSEN} disabled hidden>
          Add track…
        </option>
        {sounds.map((sound) => (
          <option key={sound.id} value={sound.id}>
            {sound.name}
          </option>
        ))}
      </select>
    </nav>
  );
}
