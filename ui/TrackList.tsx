import { useRef, useState } from "react";

import type { LeftAsItIs, Sound, SoundView, TrackSetting, TrackView } from "./bridge";
import { Fader } from "./Fader";

export interface TrackListProps {
  tracks: readonly TrackView[];
  shown: number | null;
  othersShown: boolean;
  restVolume: number;
  proposed: readonly number[];
  sounds: readonly SoundView[];
  onShow(trackId: number): void;
  onAdd(sound: Sound): void;
  onRename(trackId: number, name: string): Promise<boolean>;
  onDuplicate(trackId: number): void;
  onSound(trackId: number, sound: Sound): void;
  onDelete(trackId: number): void;
  onTrackSetting(trackId: number, setting: TrackSetting): Promise<void>;
  onOthersShown(othersShown: boolean): void;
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

const KEY_CODE_WHILE_COMPOSING = 229;

const isComposing = (event: React.KeyboardEvent) =>
  event.nativeEvent.isComposing || event.keyCode === KEY_CODE_WHILE_COMPOSING;

interface NameBoxProps {
  name: string;
  onDone(typed: string | LeftAsItIs): Promise<boolean>;
}

function NameBox({ name, onDone }: NameBoxProps) {
  const [draft, setDraft] = useState(name);
  const box = useRef<HTMLInputElement>(null);
  const typingOver = useRef(false);
  const finish = async (typed: string | LeftAsItIs) => {
    if (typingOver.current) return;
    typingOver.current = true;
    if (await onDone(typed)) return;
    typingOver.current = false;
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
      onBlur={() => finish(draft)}
      onKeyDown={(event) => {
        if (isComposing(event)) return;
        if (event.key === "Enter") finish(draft);
        else if (event.key === "Escape") finish(null);
      }}
    />
  );
}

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

type TrackNameProps = Pick<
  TrackHeadProps,
  "track" | "isShown" | "isRenaming" | "onShow" | "onStartRename" | "onRenamed" | "onRename"
>;

function TrackName({ track, isShown, isRenaming, onShow, onStartRename, onRenamed, onRename }: TrackNameProps) {
  if (isRenaming) {
    return (
      <NameBox
        name={track.name}
        onDone={async (typed) => {
          const kept = typed === null || isSameName(typed, track.name) || (await onRename(track.id, typed));
          if (kept) onRenamed();
          return kept;
        }}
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

function TrackHead({ track, isProposed, sounds, onSound, ...naming }: TrackHeadProps) {
  return (
    <div className="track-head">
      <TrackName track={track} {...naming} />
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
        onChange={choiceGivingKeysBack((sound) => onSound(track.id, sound))}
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
      </select>
    </nav>
  );
}
