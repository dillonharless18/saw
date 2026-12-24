export const SETTINGS_TITLE = "Settings";

export const SETTINGS_PANES = ["General", "Sound", "Appearance", "Claude", "Claude's Memory", "AI Apps", "Beatbox"] as const;

export type SettingsPane = (typeof SETTINGS_PANES)[number];

export const FIRST_PANE: SettingsPane = SETTINGS_PANES[0];

export const TEACHING_PANE: SettingsPane = "Beatbox";

const STEPS: Record<string, (at: number, count: number) => number> = {
  ArrowDown: (at, count) => (at + 1) % count,
  ArrowUp: (at, count) => (at - 1 + count) % count,
  Home: () => 0,
  End: (_, count) => count - 1,
};

export function paneAfterKey(pane: SettingsPane, key: string): SettingsPane | null {
  const step = STEPS[key];
  return step ? SETTINGS_PANES[step(SETTINGS_PANES.indexOf(pane), SETTINGS_PANES.length)] : null;
}
