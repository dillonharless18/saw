import { ThemeChoice, type ThemeChoiceBridge } from "./ThemeChoice";

export type AppearanceBridge = ThemeChoiceBridge;

export function AppearancePane({ bridge }: { bridge: AppearanceBridge }) {
  return (
    <div className="settings-group">
      <ThemeChoice bridge={bridge} />
    </div>
  );
}
