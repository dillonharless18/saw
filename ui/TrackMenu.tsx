import { useRef } from "react";

import type { TrackSetting, TrackView } from "./bridge";
import { movesBetweenItems, useClosedByEscapeOrAPressOutside, useFirstItemFocused } from "./menuFocus";
import { ON_OTHERS_WORDS, OTHERS_HERE_WORDS, OVERRULED_NOTE, onOthersTitle, othersHereTitle, withOverruledNote } from "./notesBehindWords";
import { useKeptOnScreen, type MenuAt } from "./useKeptOnScreen";

export interface TrackMenuProps {
  track: TrackView;
  at: MenuAt;
  several: boolean;
  overruled: boolean;
  onDuplicate(): void;
  onDelete(): void;
  onTrackSetting(setting: TrackSetting): void;
  onClose(): void;
}

const duplicateTitle = (name: string) => `Duplicate ${name}: a copy with the same notes, straight after it. ⌘Z takes it away.`;

const deleteTitle = (name: string, several: boolean) =>
  several ? `Delete ${name} and its notes. ⌘Z brings it back.` : "A project keeps at least one track, so this one cannot be deleted.";

interface CheckItemProps {
  words: string;
  checked: boolean;
  overruled: boolean;
  title: string;
  onChoose(): void;
}

function CheckItem({ words, checked, overruled, title, onChoose }: CheckItemProps) {
  return (
    <button
      type="button"
      role="menuitemcheckbox"
      aria-checked={checked}
      aria-label={words}
      className={overruled ? "track-menu-check is-overruled" : "track-menu-check"}
      title={withOverruledNote(title, overruled)}
      onClick={onChoose}
    >
      <span className="track-menu-tick" aria-hidden="true">
        {checked ? "✓" : ""}
      </span>
      <span>
        {words}
        {overruled && (
          <span className="track-menu-note" aria-hidden="true">
            {OVERRULED_NOTE}
          </span>
        )}
      </span>
    </button>
  );
}

interface BehindItemsProps {
  track: TrackView;
  overruled: boolean;
  onTrackSetting(setting: TrackSetting): void;
}

function BehindItems({ track, overruled, onTrackSetting }: BehindItemsProps) {
  return (
    <>
      <div role="separator" className="track-menu-separator" />
      <CheckItem
        words={ON_OTHERS_WORDS}
        checked={track.shownOnOthers}
        overruled={overruled}
        title={onOthersTitle(track, "Choose")}
        onChoose={() => onTrackSetting({ type: "shownOnOthers", on: !track.shownOnOthers })}
      />
      <CheckItem
        words={OTHERS_HERE_WORDS}
        checked={track.showsOthers}
        overruled={overruled}
        title={othersHereTitle(track, "Choose")}
        onChoose={() => onTrackSetting({ type: "showsOthers", on: !track.showsOthers })}
      />
    </>
  );
}

const closesOnTab = (onClose: () => void) => (event: React.KeyboardEvent) => {
  if (event.key !== "Tab") return;
  event.preventDefault();
  onClose();
};

export function TrackMenu({ track, at, several, overruled, onDuplicate, onDelete, onTrackSetting, onClose }: TrackMenuProps) {
  const menu = useRef<HTMLDivElement>(null);
  const place = useKeptOnScreen(menu, at);
  useClosedByEscapeOrAPressOutside(menu, onClose);
  useFirstItemFocused(menu, at);
  const choose = (action: () => void) => {
    onClose();
    action();
  };
  const chosen = (action: () => void) => () => choose(action);
  return (
    <div
      ref={menu}
      role="menu"
      aria-label={track.name}
      className="clip-menu track-menu"
      style={{ position: "fixed", left: place.left, top: place.top }}
      onKeyDown={(event) => {
        movesBetweenItems(event);
        closesOnTab(onClose)(event);
        event.stopPropagation();
      }}
      onMouseDown={(event) => event.stopPropagation()}
      onContextMenu={(event) => {
        event.preventDefault();
        event.stopPropagation();
      }}
    >
      <button type="button" role="menuitem" title={duplicateTitle(track.name)} onClick={chosen(onDuplicate)}>
        Duplicate
      </button>
      <button type="button" role="menuitem" title={deleteTitle(track.name, several)} disabled={!several} onClick={chosen(onDelete)}>
        Delete
      </button>
      {several && <BehindItems track={track} overruled={overruled} onTrackSetting={(setting) => choose(() => onTrackSetting(setting))} />}
    </div>
  );
}
