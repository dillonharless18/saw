import type { TryColoursOn } from "../useColourTheme";
import { ColourGallery, type ColourGalleryBridge } from "./ColourGallery";
import { ThemeChoice, type ThemeChoiceBridge } from "./ThemeChoice";

export type AppearanceBridge = ThemeChoiceBridge & ColourGalleryBridge;

export function AppearancePane({ bridge, onTryColoursOn }: { bridge: AppearanceBridge; onTryColoursOn: TryColoursOn }) {
  return (
    <>
      <div className="settings-group">
        <ThemeChoice bridge={bridge} />
      </div>
      <div className="settings-group">
        <ColourGallery bridge={bridge} onTryOn={onTryColoursOn} />
      </div>
    </>
  );
}
