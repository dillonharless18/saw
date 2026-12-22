export const SETTINGS_TITLE = "Settings";

export const SETTINGS_PANES = ["General", "Sound", "Appearance", "Beatbox", "Claude", "AI Apps"] as const;

export type SettingsPane = (typeof SETTINGS_PANES)[number];

export const FIRST_PANE: SettingsPane = SETTINGS_PANES[0];

export const TEACHING_PANE: SettingsPane = "Beatbox";

export const CLAUDE_TABS = ["Model", "Memory"] as const;

export type ClaudeTab = (typeof CLAUDE_TABS)[number];

export const FIRST_CLAUDE_TAB: ClaudeTab = CLAUDE_TABS[0];

const STEPS: Record<string, (at: number, count: number) => number> = {
  ArrowRight: (at, count) => (at + 1) % count,
  ArrowLeft: (at, count) => (at - 1 + count) % count,
  Home: () => 0,
  End: (_, count) => count - 1,
};

export function tabAfterKey<T>(tabs: readonly T[], tab: T, key: string): T | null {
  const step = STEPS[key];
  return step ? tabs[step(tabs.indexOf(tab), tabs.length)] : null;
}

export function paneAfterKey(pane: SettingsPane, key: string): SettingsPane | null {
  return tabAfterKey(SETTINGS_PANES, pane, key);
}
