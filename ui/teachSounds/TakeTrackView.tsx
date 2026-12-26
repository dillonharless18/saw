import { useState } from "react";

import type { TakeView } from "../bridge";
import { MenuPanel } from "../MenuPanel";
import { DrumLanes, DrumNote } from "./DrumLanes";
import { OtherPadItems } from "./OtherPadItems";
import { padShown } from "./teaching";
import { takeHitsPlaced, takeHitShownName, takeWords, type PlacedTakeHit } from "./takeToFix";
import { colourShown } from "./teachingViews";
import { usePadDrag } from "./useSoundDrag";
import { menuOpenersAt } from "./viewProps";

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
  return (
    <MenuPanel label={takeHitShownName(at.hit)} at={at} className="clip-menu pad-menu" onClose={onClose}>
      <OtherPadItems
        pads={pads}
        on={at.hit.pad}
        heading="This hit is"
        label={(pad) => `This hit is a ${padShown(pad)}`}
        onPad={(pad) => {
          onClose();
          onTeach(at.hit.hit, pad);
        }}
      />
    </MenuPanel>
  );
}

export function TakeTrackView({ take, busy, onTeach, onPlay }: TakeTrackViewProps) {
  const drag = usePadDrag<PlacedTakeHit>((held, pad) => onTeach(held.hit, pad), busy);
  const [menu, setMenu] = useState<TakeMenuAt | null>(null);
  const { hits, length } = takeHitsPlaced(take.hits);
  return (
    <section className="teach-take" aria-label={`Your take on ${take.track}`}>
      <h3 className="teach-take-title">Your take on {take.track}</h3>
      <p className="teach-hint">{takeWords(take.hits)}</p>
      <DrumLanes
        pads={take.taught.pads}
        hits={hits}
        padOf={(placed) => placed.pad}
        length={length}
        drag={drag}
        padHead={(pad) => <span className="teach-track-pad">{padShown(pad)}</span>}
        note={(placed) => (
          <DrumNote
            key={placed.hit}
            seconds={placed.seconds}
            colour={placed.colour === null ? UNHEARD_COLOUR : colourShown(placed.colour)}
            label={takeHitShownName(placed)}
            unclear={placed.unclear}
            held={drag.held?.hit === placed.hit}
            busy={busy}
            onGrab={drag.grab(placed)}
            onPlay={() => onPlay(placed.hit)}
            openers={menuOpenersAt((x, y) => {
              if (!busy) setMenu({ x, y, hit: placed });
            })}
          />
        )}
      />
      {menu !== null && <TakeHitMenu at={menu} pads={take.taught.pads} onTeach={onTeach} onClose={() => setMenu(null)} />}
    </section>
  );
}
