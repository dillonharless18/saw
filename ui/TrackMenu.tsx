import { useRef } from "react";

import type { TrackSetting, TrackView } from "./bridge";
import { movesBetweenItems, useClosedByEscapeOrAPressOutside, useFirstItemFocused } from "./menuFocus";

export interface TrackMenuAt {
  x: number;
  y: number;
  byKeys: boolean;
}

export interface TrackMenuProps {
  track: TrackView;
  at: TrackMenuAt;
  several: boolean;
  offersSwitches: boolean;
  allShown: boolean;
  onDuplicate(): void;
  onDelete(): void;
  onTrackSetting(setting: TrackSetting): void;
  onClose(): void;
}

export const ON_OTHERS_WORDS = "Show this track’s notes on other tracks";
export const OTHERS_HERE_WORDS = "Show other tracks’ notes here";
export const OVERRULED_NOTE = "No effect while “Show other tracks” is off.";

const duplicateTitle = (name: string) => `Duplicate ${name}: a copy with the same notes, straight after it. ⌘Z takes it away.`;

const deleteTitle = (name: string, several: boolean) =>
  several ? `Delete ${name} and its notes. ⌘Z brings it back.` : "A project keeps at least one track, so this one cannot be deleted.";

const onOthersTitle = ({ name, shownOnOthers }: TrackView) =>
  shownOnOthers
    ? `${name}’s notes are drawn behind the other tracks. Choose to keep them to this track.`
    : `${name}’s notes are drawn nowhere but on this track. Choose to show them behind the others.`;

const othersHereTitle = ({ name, showsOthers }: TrackView) =>
  showsOthers
    ? `The other tracks’ notes are drawn behind ${name}. Choose to edit it on its own.`
    : `No other track’s notes are drawn behind ${name}. Choose to show them.`;

const withOverruledNote = (title: string, overruled: boolean) => (overruled ? `${title} (${OVERRULED_NOTE})` : title);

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

export function TrackMenu({ track, at, several, offersSwitches, allShown, onDuplicate, onDelete, onTrackSetting, onClose }: TrackMenuProps) {
  const menu = useRef<HTMLDivElement>(null);
  useClosedByEscapeOrAPressOutside(menu, onClose);
  useFirstItemFocused(menu, at);
  const chosen = (action: () => void) => () => {
    onClose();
    action();
  };
  return (
    <div
      ref={menu}
      role="menu"
      aria-label={track.name}
      className="clip-menu track-menu"
      style={{ position: "fixed", left: at.x, top: at.y }}
      onKeyDown={(event) => {
        movesBetweenItems(event);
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
      {offersSwitches && (
        <>
          <div role="separator" className="track-menu-separator" />
          <CheckItem
            words={ON_OTHERS_WORDS}
            checked={track.shownOnOthers}
            overruled={!allShown}
            title={onOthersTitle(track)}
            onChoose={chosen(() => onTrackSetting({ type: "shownOnOthers", on: !track.shownOnOthers }))}
          />
          <CheckItem
            words={OTHERS_HERE_WORDS}
            checked={track.showsOthers}
            overruled={!allShown}
            title={othersHereTitle(track)}
            onChoose={chosen(() => onTrackSetting({ type: "showsOthers", on: !track.showsOthers }))}
          />
        </>
      )}
    </div>
  );
}
