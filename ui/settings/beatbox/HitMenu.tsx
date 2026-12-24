import type { TaughtSoundView } from "../../bridge";
import { MenuPanel } from "../../TrackMenu";
import { OtherPadItems } from "./OtherPadItems";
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
  const { sound, hit } = at;
  const chosen = (act: () => void) => () => {
    onClose();
    act();
  };
  return (
    <MenuPanel label={hit === null ? soundShownName(sound) : `${soundShownName(sound)}, hit ${hit + 1}`} at={at} className="clip-menu pad-menu" onClose={onClose}>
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
      <OtherPadItems
        pads={pads}
        on={sound.pad}
        heading="Move this sound to"
        label={(pad) => `Move this sound to ${padShown(pad)}`}
        onPad={(pad) => {
          onClose();
          onMove(sound.id, pad);
        }}
      />
    </MenuPanel>
  );
}
