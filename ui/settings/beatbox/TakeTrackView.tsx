import { useRef, useState, type CSSProperties } from "react";

import type { TakeView } from "../../bridge";
import { useClosedByEscapeOrAPressOutside, useFirstItemFocused } from "../../menuFocus";
import { classNames } from "./classNames";
import { padShown } from "./teaching";
import { takeHitsPlaced, takeHitShownName, takeWords, type PlacedTakeHit } from "./takeToFix";
import { colourShown } from "./teachingViews";
import { usePadDrag } from "./useSoundDrag";
import { menuOpenersAt } from "./viewProps";

const PIXELS_PER_SECOND = 160;
const LEAST_WIDTH = 480;
const UNHEARD_COLOUR = "var(--text-muted)";

interface TakeMenuAt {
  x: number;
  y: number;
  hit: PlacedTakeHit;
}

interface TakeTrackViewProps {
  take: TakeView;
  busy: boolean;
  onTeach(hit: number, pad: string): void;
  onPlay(hit: number): void;
}

function TakeHitMenu({ at, pads, onTeach, onClose }: { at: TakeMenuAt; pads: readonly string[]; onTeach(hit: number, pad: string): void; onClose(): void }) {
  const menu = useRef<HTMLDivElement>(null);
  useClosedByEscapeOrAPressOutside(menu, onClose);
  useFirstItemFocused(menu, at);
  return (
    <div ref={menu} role="menu" aria-label={takeHitShownName(at.hit)} className="clip-menu" style={{ position: "fixed", left: at.x, top: at.y }}>
      {pads
        .filter((pad) => pad !== at.hit.pad)
        .map((pad) => (
          <button
            key={pad}
            type="button"
            role="menuitem"
            onClick={() => {
              onClose();
              onTeach(at.hit.hit, pad);
            }}
          >
            This hit is a {padShown(pad)}
          </button>
        ))}
    </div>
  );
}

export function TakeTrackView({ take, busy, onTeach, onPlay }: TakeTrackViewProps) {
  const drag = usePadDrag<PlacedTakeHit>((held, pad) => onTeach(held.hit, pad), busy);
  const [menu, setMenu] = useState<TakeMenuAt | null>(null);
  const { hits, length } = takeHitsPlaced(take.hits);
  const width = Math.max(LEAST_WIDTH, Math.ceil(length * PIXELS_PER_SECOND));
  const rows = [...take.taught.pads].reverse();
  return (
    <section className="teach-take" aria-label={`Your take on ${take.track}`}>
      <h3 className="teach-take-title">Your take on {take.track}</h3>
      <p className="settings-hint">{takeWords(take.hits)}</p>
      <div className="teach-view">
        <div className="teach-track">
          <div className="teach-track-pads">
            {rows.map((pad) => (
              <span key={pad} className="teach-track-pad">
                {padShown(pad)}
              </span>
            ))}
          </div>
          <div className="teach-track-lane">
            <div className="teach-track-rows" style={{ width: `max(100%, ${width}px)` }}>
              {rows.map((pad) => (
                <div key={pad} role="group" aria-label={padShown(pad)} className={classNames("teach-track-row", drag.over === pad && "is-over")} {...drag.target(pad)}>
                  {hits
                    .filter((placed) => placed.pad === pad)
                    .map((placed) => (
                      <button
                        key={placed.hit}
                        type="button"
                        className={classNames("teach-note", placed.unclear && "is-unclear", drag.held?.hit === placed.hit && "is-held")}
                        style={{ left: placed.seconds * PIXELS_PER_SECOND, "--sound": placed.colour === null ? UNHEARD_COLOUR : colourShown(placed.colour) } as CSSProperties}
                        aria-label={takeHitShownName(placed)}
                        disabled={busy}
                        onPointerDown={drag.grab(placed)}
                        onClick={() => onPlay(placed.hit)}
                        {...menuOpenersAt((x, y) => {
                          if (!busy) setMenu({ x, y, hit: placed });
                        })}
                      />
                    ))}
                </div>
              ))}
            </div>
          </div>
        </div>
      </div>
      {menu !== null && <TakeHitMenu at={menu} pads={take.taught.pads} onTeach={onTeach} onClose={() => setMenu(null)} />}
    </section>
  );
}
