export const SETTINGS_TITLE = "Settings";

export const SETTINGS_PANES = ["General", "Sound", "Appearance", "Beatbox", "Claude", "AI Apps"] as const;

export type SettingsPane = (typeof SETTINGS_PANES)[number];

export const FIRST_PANE: SettingsPane = SETTINGS_PANES[0];

export const TEACHING_PANE: SettingsPane = "Beatbox";

const STEPS: Record<string, (at: number, count: number) => number> = {
  ArrowRight: (at, count) => (at + 1) % count,
  ArrowLeft: (at, count) => (at - 1 + count) % count,
  Home: () => 0,
  End: (_, count) => count - 1,
};

export function paneAfterKey(pane: SettingsPane, key: string): SettingsPane | null {
  const step = STEPS[key];
  return step ? SETTINGS_PANES[step(SETTINGS_PANES.indexOf(pane), SETTINGS_PANES.length)] : null;
}
