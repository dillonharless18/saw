import type { CSSProperties } from "react";

import { padShown } from "./teaching";
import { colourShown, soundShownName, stacksOf } from "./teachingViews";
import { lit, menuOpenedOn, type TeachingViewProps } from "./viewProps";

export function StacksView({ taught, picked, busy, drag, onPick, onPlayHit, onMenu }: TeachingViewProps) {
  const stacks = stacksOf(taught.sounds, taught.pads);
  return (
    <div className="teach-stacks">
      {taught.pads.map((pad) => {
        const landed = stacks.get(pad) ?? [];
        return (
          <div key={pad} role="group" aria-label={padShown(pad)} className={lit("teach-stack", drag.over === pad && "is-over", picked === pad && "is-picked")} {...drag.target(pad)}>
            <ul className="teach-stack-hits" aria-label={`Landed on ${padShown(pad)}`}>
              {landed.map(({ sound, hit }) => (
                <li key={`${sound.id}-${hit}`}>
                  <button
                    type="button"
                    className={lit("teach-block", drag.held?.id === sound.id && "is-held")}
                    style={{ "--sound": colourShown(sound.colour) } as CSSProperties}
                    aria-label={`${soundShownName(sound)}, hit ${hit + 1}`}
                    disabled={busy}
                    onPointerDown={drag.grab(sound)}
                    onClick={() => onPlayHit(sound.id, hit)}
                    onContextMenu={menuOpenedOn(sound, hit, onMenu)}
                  />
                </li>
              ))}
            </ul>
            <button type="button" className="teach-stack-pad" aria-pressed={picked === pad} disabled={busy} onClick={() => onPick(pad)}>
              {padShown(pad)}
              <span className="teach-stack-count">{landed.length}</span>
            </button>
          </div>
        );
      })}
    </div>
  );
}
