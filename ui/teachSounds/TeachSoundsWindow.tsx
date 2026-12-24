import { useEffect } from "react";

import { clickGivingKeysBack } from "../givingKeysBack";
import { closingOnEscape } from "../keyPress";
import { useMovedWindow } from "../useMovedWindow";
import { placedWithin, type Place, type Size } from "../windowPlace";
import { TeachingScreen, type TeachingBridge } from "./TeachingScreen";
import { TEACH_YOUR_SOUNDS } from "./teachSoundsState";

export const WIDEST = 960;
const ROOM_KEPT_ROUND_IT = 16;
const WANTED_PLACE: Place = { left: 150, top: 40 };

export function firstPlaceIn(viewport: Size): Place {
  return placedWithin(WANTED_PLACE, { width: Math.min(WIDEST, viewport.width - ROOM_KEPT_ROUND_IT), height: 0 }, viewport);
}

export interface TeachSoundsWindowProps {
  bridge: TeachingBridge;
  raised: number;
  take: number | null;
  onTaught(aTakeShows: boolean): void;
  onNoTake(): void;
  onClose(): void;
}

export function TeachSoundsWindow({ bridge, raised, take, onTaught, onNoTake, onClose }: TeachSoundsWindowProps) {
  const { place, own, startMoving } = useMovedWindow(firstPlaceIn({ width: window.innerWidth, height: window.innerHeight }));
  useEffect(() => {
    own.current?.focus();
  }, [own, raised]);

  return (
    <section
      ref={own}
      className="teach-window"
      role="dialog"
      aria-modal="false"
      aria-label={TEACH_YOUR_SOUNDS}
      tabIndex={-1}
      style={{ left: place.left, top: place.top }}
      onKeyDown={closingOnEscape(onClose)}
    >
      <header className="teach-window-bar" onMouseDown={startMoving}>
        <h2 className="teach-window-title">{TEACH_YOUR_SOUNDS}</h2>
        <button type="button" className="teach-window-close" aria-label={`Close ${TEACH_YOUR_SOUNDS}`} title="Close" onClick={clickGivingKeysBack(onClose)}>
          ×
        </button>
      </header>
      <div className="teach-window-body">
        <TeachingScreen bridge={bridge} take={take} onTaught={onTaught} onNoTake={onNoTake} />
      </div>
    </section>
  );
}
