import { useRef, useState, type ReactNode } from "react";

import type { TrackSetting, TrackView } from "./bridge";
import { movesBetweenItems, useClosedByEscapeOrAPressOutside, useFirstItemFocused } from "./menuFocus";
import { ON_OTHERS_WORDS, OTHERS_HERE_WORDS, OVERRULED_NOTE, onOthersTitle, othersHereTitle, withOverruledNote } from "./notesBehindWords";
import { TRACK_COLOURS, colourWords, trackColourStyle, type TrackColour } from "./trackColours";
import { useKeptOnScreen, type MenuAt } from "./useKeptOnScreen";

export interface TrackMenuProps {
  track: TrackView;
  at: MenuAt;
  several: boolean;
  overruled: boolean;
  exportWords: string | null;
  onDuplicate(): void;
  onDelete(): void;
  onExport(): void;
  onTrackSetting(setting: TrackSetting): void;
  onColour(colour: TrackColour): void;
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

const exportTitle = (name: string) => `Write ${name} alone as a MIDI file, with its notes, its words, the tempo and the time signature, where you choose.`;

const colourTitle = (name: string, colour: TrackColour) => `Draw ${name} in ${colour}: its head, strip, song map row and clips. ⌘Z takes it back.`;

interface ColourItemsProps {
  track: TrackView;
  onColour(colour: TrackColour): void;
}

function ColourItems({ track, onColour }: ColourItemsProps) {
  return (
    <div role="group" aria-label="Colour" className="track-menu-colours">
        {TRACK_COLOURS.map((colour) => (
          <button
            key={colour}
            type="button"
            role="menuitemradio"
            aria-checked={track.colour === colour}
            className="track-menu-colour"
            title={colourTitle(track.name, colour)}
            style={trackColourStyle(colour)}
            onClick={() => onColour(colour)}
          >
            {colourWords(colour)}
          </button>
        ))}
    </div>
  );
}

const closingFirst = (onClose: () => void) => (action: () => void) => {
  onClose();
  action();
};

const closesOnTab = (onClose: () => void) => (event: React.KeyboardEvent) => {
  if (event.key !== "Tab") return;
  event.preventDefault();
  onClose();
};

interface MenuPanelProps {
  label: string;
  at: MenuAt;
  className: string;
  onClose(): void;
  children: ReactNode;
}

export function MenuPanel({ label, at, className, onClose, children }: MenuPanelProps) {
  const menu = useRef<HTMLDivElement>(null);
  const place = useKeptOnScreen(menu, at);
  useClosedByEscapeOrAPressOutside(menu, onClose);
  useFirstItemFocused(menu, at);
  return (
    <div
      ref={menu}
      role="menu"
      aria-label={label}
      className={className}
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
      {children}
    </div>
  );
}

export function TrackMenu({ track, at, several, overruled, exportWords, onDuplicate, onDelete, onExport, onTrackSetting, onColour, onClose }: TrackMenuProps) {
  const choose = closingFirst(onClose);
  const chosen = (action: () => void) => () => choose(action);
  return (
    <MenuPanel label={track.name} at={at} className="clip-menu track-menu" onClose={onClose}>
      <button type="button" role="menuitem" title={duplicateTitle(track.name)} onClick={chosen(onDuplicate)}>
        Duplicate
      </button>
      <button type="button" role="menuitem" title={deleteTitle(track.name, several)} disabled={!several} onClick={chosen(onDelete)}>
        Delete
      </button>
      {exportWords !== null && (
        <button type="button" role="menuitem" title={exportTitle(track.name)} onClick={chosen(onExport)}>
          {exportWords}
        </button>
      )}
      {several && <BehindItems track={track} overruled={overruled} onTrackSetting={(setting) => choose(() => onTrackSetting(setting))} />}
      <div role="separator" className="track-menu-separator" />
      <ColourItems track={track} onColour={(colour) => choose(() => onColour(colour))} />
    </MenuPanel>
  );
}

export type TrackColourMenuProps = Pick<TrackMenuProps, "track" | "at" | "onColour" | "onClose">;

export function TrackColourMenu({ track, at, onColour, onClose }: TrackColourMenuProps) {
  return (
    <MenuPanel label={track.name} at={at} className="clip-menu track-menu" onClose={onClose}>
      <ColourItems track={track} onColour={(colour) => closingFirst(onClose)(() => onColour(colour))} />
    </MenuPanel>
  );
}

export const MENU_KEYS = "Shift+F10 ContextMenu";

const asksForMenu = (event: React.KeyboardEvent) =>
  event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey && !event.metaKey && !event.ctrlKey && !event.altKey);

const menuUnder = (element: Element | null): MenuAt => {
  const { left, bottom } = element?.getBoundingClientRect() ?? { left: 0, bottom: 0 };
  return { x: left, y: bottom };
};

export function useMenuOpener(isRenaming: boolean, anchor: string) {
  const [at, setAt] = useState<MenuAt | null>(null);
  const opener = useRef<HTMLElement | null>(null);
  return {
    at,
    openAtPointer(event: React.MouseEvent<HTMLElement>) {
      if (isRenaming) return;
      event.preventDefault();
      opener.current = null;
      setAt({ x: event.clientX, y: event.clientY });
    },
    openFromKeys(event: React.KeyboardEvent<HTMLElement>) {
      if (isRenaming || !asksForMenu(event)) return;
      event.preventDefault();
      event.stopPropagation();
      opener.current = event.target as HTMLElement;
      setAt(menuUnder(event.currentTarget.querySelector(anchor)));
    },
    close() {
      setAt(null);
      opener.current?.focus();
    },
  };
}
