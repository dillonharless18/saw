import type { MouseEvent } from "react";

import type { TaughtSoundView, TaughtView } from "../../bridge";
import type { HitMenuAt } from "./HitMenu";
import type { SoundDrag } from "./useSoundDrag";

export interface TeachingViewProps {
  taught: TaughtView;
  picked: string | null;
  busy: boolean;
  drag: SoundDrag;
  onPick(pad: string): void;
  onPlaySound(id: number): void;
  onPlayHit(id: number, hit: number): void;
  onPlayPad(pad: string): void;
  onMenu(at: HitMenuAt): void;
}

export function menuOpenedOn(sound: TaughtSoundView, hit: number, onMenu: (at: HitMenuAt) => void) {
  return (event: MouseEvent) => {
    event.preventDefault();
    onMenu({ x: event.clientX, y: event.clientY, sound, hit });
  };
}

export function lit(...parts: (string | false)[]): string {
  return parts.filter(Boolean).join(" ");
}
