import { useLayoutEffect, useRef, useState } from "react";

import type { TrackSetting, TrackView } from "./bridge";
import { movesBetweenItems, useClosedByEscapeOrAPressOutside, useFirstItemFocused } from "./menuFocus";
import { placedWithin, type Place } from "./windowPlace";

export interface TrackMenuAt {
  x: number;
  y: number;
}

export interface TrackMenuProps {
  track: TrackView;
  at: TrackMenuAt;
  several: boolean;
  offersSwitches: boolean;
  overruled: boolean;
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

function useKeptOnScreen(menu: React.RefObject<HTMLElement | null>, at: TrackMenuAt): Place {
  const [place, setPlace] = useState<Place>({ left: at.x, top: at.y });
  useLayoutEffect(() => {
    const size = menu.current?.getBoundingClientRect() ?? { width: 0, height: 0 };
    setPlace(placedWithin({ left: at.x, top: at.y }, size, { width: window.innerWidth, height: window.innerHeight }));
  }, [menu, at]);
  return place;
}

const closesOnTab = (onClose: () => void) => (event: React.KeyboardEvent) => {
  if (event.key !== "Tab") return;
  event.preventDefault();
  onClose();
};

export function TrackMenu({ track, at, several, offersSwitches, overruled, onDuplicate, onDelete, onTrackSetting, onClose }: TrackMenuProps) {
  const menu = useRef<HTMLDivElement>(null);
  const place = useKeptOnScreen(menu, at);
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
      {offersSwitches && (
        <>
          <div role="separator" className="track-menu-separator" />
          <CheckItem
            words={ON_OTHERS_WORDS}
            checked={track.shownOnOthers}
            overruled={overruled}
            title={onOthersTitle(track)}
            onChoose={chosen(() => onTrackSetting({ type: "shownOnOthers", on: !track.shownOnOthers }))}
          />
          <CheckItem
            words={OTHERS_HERE_WORDS}
            checked={track.showsOthers}
            overruled={overruled}
            title={othersHereTitle(track)}
            onChoose={chosen(() => onTrackSetting({ type: "showsOthers", on: !track.showsOthers }))}
          />
        </>
      )}
    </div>
  );
}
