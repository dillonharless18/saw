import { useMemo } from "react";

import type { TryColoursOn } from "../useColourTheme";
import { velocityAsYouDragKept, type VelocityAsYouDragBridge } from "../velocityAsYouDrag";
import { ColourGallery, type ColourGalleryBridge } from "./ColourGallery";
import { SwitchRow } from "./SwitchRow";
import { ThemeChoice, type ThemeChoiceBridge } from "./ThemeChoice";

export type AppearanceBridge = ThemeChoiceBridge & ColourGalleryBridge & VelocityAsYouDragBridge;

export function AppearancePane({ bridge, onTryColoursOn }: { bridge: AppearanceBridge; onTryColoursOn: TryColoursOn }) {
  const velocityAsYouDrag = useMemo(() => velocityAsYouDragKept(bridge), [bridge]);
  return (
    <>
      <div className="settings-group">
        <ThemeChoice bridge={bridge} />
      </div>
      <div className="settings-group">
        <ColourGallery bridge={bridge} onTryOn={onTryColoursOn} />
      </div>
      <SwitchRow kept={velocityAsYouDrag} label="Show Velocity as You Drag">
        Each bar in the velocity lane is as strong as its note, and a drag in the lane shades the notes it sets as it goes. Off, the bars are solid and the notes change when you let go.
      </SwitchRow>
    </>
  );
}
