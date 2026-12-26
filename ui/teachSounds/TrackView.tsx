import type { CSSProperties } from "react";

import { padShown } from "./teaching";
import { colourShown, laneWidth, PIXELS_PER_SECOND, soundShownName, timeLine } from "./teachingViews";
import { classNames } from "./classNames";
import { useRowsInView } from "./useRowsInView";
import { menuOpeners, type TeachingViewProps } from "./viewProps";


export function TrackView({ taught, picked, busy, drag, onPick, onPlayHit, onMenu }: TeachingViewProps) {
  const line = timeLine(taught.sounds);
  const width = laneWidth(line.length);
  const rows = [...taught.pads].reverse();
  const scroller = useRowsInView<HTMLDivElement>(
    rows,
    taught.sounds.map((sound) => sound.pad),
  );
  return (
    <div ref={scroller} className="teach-track">
      <div className="teach-track-pads">
        {rows.map((pad) => (
          <button
            key={pad}
            type="button"
            className={classNames("teach-track-pad", picked === pad && "is-picked")}
            aria-pressed={picked === pad}
            disabled={busy}
            onClick={() => onPick(pad)}
          >
            {padShown(pad)}
          </button>
        ))}
      </div>
      <div className="teach-track-lane">
        <div className="teach-track-rows" style={{ width: `max(100%, ${width}px)` }}>
          {line.phrases.slice(1).map((phrase) => (
            <span key={phrase.start} className="teach-track-phrase-edge" style={{ left: phrase.start * PIXELS_PER_SECOND }} aria-hidden="true" />
          ))}
          {rows.map((pad) => (
            <div
              key={pad}
              role="group"
              aria-label={padShown(pad)}
              className={classNames("teach-track-row", drag.over === pad && "is-over", picked === pad && "is-picked")}
              {...drag.target(pad)}
            >
              {line.hits
                .filter((placed) => placed.sound.pad === pad)
                .map(({ sound, hit, seconds }) => (
                  <button
                    key={`${sound.id}-${hit}`}
                    type="button"
                    className={classNames("teach-note", drag.held?.id === sound.id && "is-held")}
                    style={{ left: seconds * PIXELS_PER_SECOND, "--sound": colourShown(sound.colour) } as CSSProperties}
                    aria-label={`${soundShownName(sound)}, hit ${hit + 1}`}
                    disabled={busy}
                    onPointerDown={drag.grab(sound)}
                    onClick={() => onPlayHit(sound.id, hit)}
                    {...menuOpeners(sound, hit, onMenu)}
                  />
                ))}
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
