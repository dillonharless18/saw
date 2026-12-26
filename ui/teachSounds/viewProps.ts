import type { KeyboardEvent, MouseEvent } from "react";

import type { TaughtSoundView, TaughtView } from "../bridge";
import { MENU_KEYS, asksForMenu } from "../menuKeys";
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
  onRemoveRecording(recording: number | null): void;
}

export function menuOpeners(sound: TaughtSoundView, hit: number | null, onMenu: (at: HitMenuAt) => void) {
  return menuOpenersAt((x, y) => onMenu({ x, y, sound, hit }));
}

export type MenuOpeners = ReturnType<typeof menuOpenersAt>;

export function menuOpenersAt(onMenuAt: (x: number, y: number) => void) {
  return {
    "aria-keyshortcuts": MENU_KEYS,
    onContextMenu: (event: MouseEvent) => {
      event.preventDefault();
      onMenuAt(event.clientX, event.clientY);
    },
    onKeyDown: (event: KeyboardEvent<HTMLElement>) => {
      if (!asksForMenu(event)) return;
      event.preventDefault();
      const { left, bottom } = event.currentTarget.getBoundingClientRect();
      onMenuAt(left, bottom);
    },
  };
}
