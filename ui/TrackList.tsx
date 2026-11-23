// The project's tracks, down the left of the editor: which there are, which
// one is showing, a way to add one, and which tracks' notes are drawn behind
// the one being edited.

import { useRef, useState } from "react";

import type { TrackView } from "./bridge";
import type { NotesBehind } from "./tracks";

export interface TrackListProps {
  tracks: readonly TrackView[];
  /** The id of the track showing in the editor. */
  shown: number | null;
  /** Which of the other tracks' notes are drawn behind the one showing. */
  notesBehind: NotesBehind;
  /** Show this track in the editor. */
  onShow(trackId: number): void;
  /** Add a track. */
  onAdd(): void;
  /** Call this track `name`. The core decides whether it can be: resolves to whether it could. */
  onRename(trackId: number, name: string): Promise<boolean>;
  /** Take this track away, with its notes. */
  onDelete(trackId: number): void;
  /** Change which of the other tracks' notes are drawn behind. */
  onNotesBehind(notesBehind: NotesBehind): void;
}

/** `ids` with `id` in it if it was not, and without it if it was. */
const toggled = (ids: readonly number[], id: number) =>
  ids.includes(id) ? ids.filter((other) => other !== id) : [...ids, id];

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
  on: boolean;
  /** What it does now, and what a click would do. */
  title: string;
  /** Whether the switch for all tracks is off, so that this one has no effect for now. */
  overruled?: boolean;
  onFlip(): void;
}

/** An on/off switch in the track list. */
function Switch({ label, owner, on, title, overruled = false, onFlip }: SwitchProps) {
  return (
    <button
      type="button"
      className={overruled ? "quiet track-switch is-overruled" : "quiet track-switch"}
      aria-pressed={on}
      aria-label={owner ? `${owner}: ${label.toLowerCase()}` : undefined}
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
  notesBehind,
  onShow,
  onAdd,
  onRename,
  onDelete,
  onNotesBehind,
}: TrackListProps) {
  const { all, unseen, unseeing } = notesBehind;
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
          onFlip={() => onNotesBehind({ ...notesBehind, all: !all })}
        />
      )}
      <ul className="track-rows">
        {tracks.map((track) => {
          const seen = !unseen.includes(track.id);
          const sees = !unseeing.includes(track.id);
          return (
            // A block for each track: its name on a line of its own, its switches under it.
            <li key={track.id} className="track-row">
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
                      onFlip={() =>
                        onNotesBehind({
                          ...notesBehind,
                          unseen: toggled(unseen, track.id),
                        })
                      }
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
                      onFlip={() =>
                        onNotesBehind({
                          ...notesBehind,
                          unseeing: toggled(unseeing, track.id),
                        })
                      }
                    />
                  </div>
                )}
                {/* Put away while the name is open: neither should cut across the typing. */}
                {renaming !== track.id && (
                  <>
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
      <button type="button" className="quiet" title="Add a synth track" onClick={onClick(onAdd)}>
        Add track
      </button>
    </nav>
  );
}
