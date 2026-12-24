import type { CSSProperties } from "react";

import { padShown } from "./teaching";
import { colourShown, hitsShown, soundShownName, soundsOn, soundsShown } from "./teachingViews";
import { classNames } from "./classNames";
import { pieceOf } from "./kitPieces";
import { menuOpeners, type TeachingViewProps } from "./viewProps";

function dotPlace(place: number, count: number): CSSProperties {
  const turn = -Math.PI / 2 + (place * 2 * Math.PI) / Math.max(count, 1);
  return { left: `${50 + 50 * Math.cos(turn)}%`, top: `${50 + 50 * Math.sin(turn)}%` };
}

export function KitView({ taught, picked, busy, drag, onPick, onPlaySound, onPlayPad, onMenu }: TeachingViewProps) {
  return (
    <div className="teach-kit">
      {taught.pads.map((pad) => {
        const piece = pieceOf(pad);
        const sounds = soundsOn(taught.sounds, pad);
        const style = { left: `${piece.x}%`, top: `${piece.y}%`, height: `${piece.size}%` } as CSSProperties;
        return (
          <div
            key={pad}
            role="group"
            aria-label={padShown(pad)}
            className={classNames("kit-piece", `is-${piece.shape}`, drag.over === pad && "is-over", picked === pad && "is-picked")}
            style={style}
            {...drag.target(pad)}
          >
            <button
              type="button"
              className="kit-piece-face"
              aria-pressed={picked === pad}
              aria-label={`${padShown(pad)}, ${soundsShown(sounds.length)}`}
              disabled={busy}
              onClick={() => {
                onPick(pad);
                if (sounds.length > 0) onPlayPad(pad);
              }}
            >
              <span className="kit-piece-name">{padShown(pad)}</span>
            </button>
            {sounds.map((sound, place) => (
              <button
                key={sound.id}
                type="button"
                className={classNames("kit-dot", drag.held?.id === sound.id && "is-held")}
                style={{ ...dotPlace(place, sounds.length), "--sound": colourShown(sound.colour) } as CSSProperties}
                aria-label={`${soundShownName(sound)}, ${hitsShown(sound.hits.length)}`}
                title={soundShownName(sound)}
                disabled={busy}
                onPointerDown={drag.grab(sound)}
                onClick={() => onPlaySound(sound.id)}
                {...menuOpeners(sound, null, onMenu)}
              />
            ))}
          </div>
        );
      })}
    </div>
  );
}
