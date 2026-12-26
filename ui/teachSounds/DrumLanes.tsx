import { Fragment, type CSSProperties, type PointerEvent, type ReactNode } from "react";

import { classNames } from "./classNames";
import { padShown } from "./teaching";
import { laneWidth, PIXELS_PER_SECOND } from "./teachingViews";
import { useRowsInView } from "./useRowsInView";
import type { PadDrag } from "./useSoundDrag";
import type { MenuOpeners } from "./viewProps";

interface DrumLanesProps<Hit> {
  pads: readonly string[];
  hits: readonly Hit[];
  padOf(hit: Hit): string;
  length: number;
  drag: Pick<PadDrag<unknown>, "over" | "target">;
  picked?: string | null;
  padHead(pad: string): ReactNode;
  note(hit: Hit): ReactNode;
}

export function DrumLanes<Hit>({ pads, hits, padOf, length, drag, picked, padHead, note }: DrumLanesProps<Hit>) {
  const rows = [...pads].reverse();
  const scroller = useRowsInView<HTMLDivElement>(rows, hits.map(padOf));
  return (
    <div className="teach-view">
      <div ref={scroller} className="teach-track">
        <div className="teach-track-pads">
          {rows.map((pad) => (
            <Fragment key={pad}>{padHead(pad)}</Fragment>
          ))}
        </div>
        <div className="teach-track-lane">
          <div className="teach-track-rows" style={{ width: `max(100%, ${laneWidth(length)}px)` }}>
            {rows.map((pad) => (
              <div
                key={pad}
                role="group"
                aria-label={padShown(pad)}
                className={classNames("teach-track-row", drag.over === pad && "is-over", picked === pad && "is-picked")}
                {...drag.target(pad)}
              >
                {hits.filter((hit) => padOf(hit) === pad).map((hit) => note(hit))}
              </div>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}

interface DrumNoteProps {
  seconds: number;
  colour: string;
  label: string;
  unclear?: boolean;
  held: boolean;
  busy: boolean;
  onGrab(event: PointerEvent): void;
  onPlay(): void;
  openers: MenuOpeners;
}

export function DrumNote({ seconds, colour, label, unclear = false, held, busy, onGrab, onPlay, openers }: DrumNoteProps) {
  return (
    <button
      type="button"
      className={classNames("teach-note", unclear && "is-unclear", held && "is-held")}
      style={{ left: seconds * PIXELS_PER_SECOND, "--sound": colour } as CSSProperties}
      aria-label={label}
      disabled={busy}
      onPointerDown={onGrab}
      onClick={onPlay}
      {...openers}
    />
  );
}
