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
  const all = othersShown;
  // The track whose name is open for typing, if one is.
  const [renaming, setRenaming] = useState<number | null>(null);
  // With one track there are no other tracks' notes to show or hide.
  const several = tracks.length > 1;
  return (
    <nav className="track-list" aria-label="Tracks">
      {several && (
        <Switch
          label="Show other tracks"
          on={all}
          title={
            all
              ? "The other tracks\u2019 notes are drawn as outlines behind the track you are editing. Click to hide them all."
              : "No track\u2019s notes are drawn behind another. Click to show them again."
          }
          onFlip={() => onOthersShown(!all)}
        />
      )}
      <ul className="track-rows">
        {tracks.map((track) => {
          const { shownOnOthers: seen, showsOthers: sees } = track;
          return (
            // A block for each track: its name and its sound on the first line, its mix and its switches under it.
            <li key={track.id} className="track-row">
              <div className="track-head">
                {renaming === track.id ? (
                  <NameBox
                    name={track.name}
                    onDone={async (name) => {
                      // A name that is no different is not asked for; the rest is for the core to judge.
                      const kept = name === null || name.trim() === track.name || (await onRename(track.id, name));
                      if (kept) setRenaming(null);
                      return kept;
                    }}
                  />
                ) : (
                  <button
                    type="button"
                    className={track.id === shown ? "track is-shown" : "track"}
                    aria-current={track.id === shown ? "true" : undefined}
                    title={`${
                      track.id === shown ? `${track.name} is showing in the editor` : `Show ${track.name} in the editor`
                    }. Double-click to rename it.`}
                    onClick={onClick(() => onShow(track.id))}
                    onDoubleClick={() => setRenaming(track.id)}
                  >
                    {track.name}
                  </button>
                )}
                {proposed.includes(track.id) && (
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
              <div className="track-mix" role="group" aria-label={`${track.name}: mix`}>
                <Switch
                  label="M"
                  name={`${track.name}: mute`}
                  on={track.muted}
                  title={track.muted ? `${track.name} is muted. Click to hear it again.` : `Mute ${track.name}.`}
                  onFlip={() => onTrackSetting(track.id, { type: "muted", on: !track.muted })}
                />
                <Switch
                  label="S"
                  name={`${track.name}: solo`}
                  on={track.soloed}
                  title={
                    track.soloed
                      ? `${track.name} is soloed: tracks that are not soloed are silent. Click to end it.`
                      : `Solo ${track.name}: hear it without the tracks that are not soloed.`
                  }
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
              <div className="track-tools">
                {several && (
                  <div className="track-switches" role="group" aria-label={`${track.name}: other tracks\u2019 notes`}>
                    <Switch
                      label="On others"
                      owner={track.name}
                      on={seen}
                      overruled={!all}
                      title={
                        seen
                          ? `${track.name}\u2019s notes are drawn behind the other tracks. Click to keep them to this track.`
                          : `${track.name}\u2019s notes are drawn nowhere but on this track. Click to show them behind the others.`
                      }
                      onFlip={() => onTrackSetting(track.id, { type: "shownOnOthers", on: !seen })}
                    />
                    <Switch
                      label="Others here"
                      owner={track.name}
                      on={sees}
                      overruled={!all}
                      title={
                        sees
                          ? `The other tracks\u2019 notes are drawn behind ${track.name}. Click to edit it on its own.`
                          : `No other track\u2019s notes are drawn behind ${track.name}. Click to show them.`
                      }
                      onFlip={() => onTrackSetting(track.id, { type: "showsOthers", on: !sees })}
                    />
                  </div>
                )}
                {/* Put away while the name is open: neither should cut across the typing. */}
                {renaming !== track.id && (
                  <>
                    <button
                      type="button"
                      className="quiet track-tool"
                      aria-label={`Duplicate ${track.name}`}
                      title={`Duplicate ${track.name}: a copy with the same notes, straight after it. \u2318Z takes it away.`}
                      onClick={(event) => {
                        // The second click of a double-click would land on a row that has moved.
                        if (event.detail > 1) return;
                        onClick(() => onDuplicate(track.id))(event);
                      }}
                    >
                      ⧉
                    </button>
                    <button
                      type="button"
                      className="quiet track-tool"
                      aria-label={`Rename ${track.name}`}
                      title={`Rename ${track.name}`}
                      onClick={() => setRenaming(track.id)}
                    >
                      ✎
                    </button>
                    <button
                      type="button"
                      className="quiet track-tool"
                      aria-label={`Delete ${track.name}`}
                      title={
                        several
                          ? `Delete ${track.name} and its notes. \u2318Z brings it back.`
                          : "A project keeps at least one track, so this one cannot be deleted."
                      }
                      disabled={!several}
                      onClick={(event) => {
                        // The second click of a double-click would land on the track that moved up into this one's place.
                        if (event.detail > 1) return;
                        onClick(() => onDelete(track.id))(event);
                      }}
                    >
                      ✕
                    </button>
                  </>
                )}
              </div>
            </li>
          );
        })}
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
