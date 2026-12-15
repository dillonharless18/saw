import { useRef } from "react";

import type { TaughtSoundView } from "../../bridge";
import { useClosedByEscapeOrAPressOutside, useFirstItemFocused } from "../../menuFocus";
import { padShown } from "./teaching";
import { soundShownName } from "./teachingViews";

export interface HitMenuAt {
  x: number;
  y: number;
  sound: TaughtSoundView;
  hit: number | null;
}

interface HitMenuProps {
  at: HitMenuAt;
  pads: readonly string[];
  onSplit(id: number, hit: number): void;
  onMove(id: number, pad: string): void;
  onClose(): void;
}

export function HitMenu({ at, pads, onSplit, onMove, onClose }: HitMenuProps) {
  const menu = useRef<HTMLDivElement>(null);
  useClosedByEscapeOrAPressOutside(menu, onClose);
  useFirstItemFocused(menu, at);
  const { sound, hit } = at;
  const chosen = (act: () => void) => () => {
    onClose();
    act();
  };
  return (
    <div
      ref={menu}
      role="menu"
      aria-label={hit === null ? soundShownName(sound) : `${soundShownName(sound)}, hit ${hit + 1}`}
      className="clip-menu"
      style={{ position: "fixed", left: at.x, top: at.y }}
    >
      {hit !== null && (
        <>
          <button
            type="button"
            role="menuitem"
            disabled={sound.hits.length < 2}
            title={sound.hits.length < 2 ? "This is the sound's only hit" : undefined}
            onClick={chosen(() => onSplit(sound.id, hit))}
          >
            This hit is a different sound
          </button>
          <hr className="hit-menu-divider" />
        </>
      )}
      {pads
        .filter((pad) => pad !== sound.pad)
        .map((pad) => (
          <button key={pad} type="button" role="menuitem" onClick={chosen(() => onMove(sound.id, pad))}>
            Move this sound to {padShown(pad)}
          </button>
        ))}
    </div>
  );
}
