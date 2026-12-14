import type { Bridge, ProjectView } from "./bridge";
import { clickAfter } from "./settings/click";
import { trackHeadsAfter } from "./trackHeads";
import type { ViewPlan } from "./viewChange";

type SettingsCall = () => Promise<ProjectView>;

export type SettingsBridge = Pick<Bridge, "setOthersShown" | "setRecordInput" | "setKeySnap" | "setMetronome" | "setCountIn" | "setRecordSnap" | "setClipsShown" | "setSoundMenus" | "setGrid" | "setTrackSetting">;

const whenAsked = <T>(value: T | null, set: (value: T) => Promise<ProjectView>): SettingsCall[] => (value === null ? [] : [() => set(value)]);

export function settingsCallsFor(plan: ViewPlan, bridge: SettingsBridge): SettingsCall[] {
  return [
    ...whenAsked(plan.othersShown, (shown) => bridge.setOthersShown(shown)),
    ...whenAsked(plan.recordInput, (input) => bridge.setRecordInput(input)),
    ...whenAsked(plan.keySnap, (on) => bridge.setKeySnap(on)),
    ...whenAsked(plan.metronome, (on) => bridge.setMetronome(on)),
    ...whenAsked(plan.countIn, (on) => bridge.setCountIn(on)),
    ...whenAsked(plan.recordSnap, (on) => bridge.setRecordSnap(on)),
    ...whenAsked(plan.clipsShown, (shown) => bridge.setClipsShown(shown)),
    ...whenAsked(plan.soundMenus, (shown) => bridge.setSoundMenus(shown)),
    ...whenAsked(plan.gridTicks, (ticks) => bridge.setGrid(ticks)),
    ...plan.settings.map(({ trackId, setting }) => () => bridge.setTrackSetting(trackId, setting)),
  ];
}

export interface AppSettingCall {
  notChanged: string;
  set: () => Promise<void>;
}

export type AppSettingsBridge = Pick<Bridge, "clickSound" | "setClickSound" | "trackHeads" | "setTrackHeads" | "setTheme">;

const appSettingWhenAsked = <T>(value: T | null, notChanged: string, set: (value: T) => Promise<void>): AppSettingCall[] =>
  value === null ? [] : [{ notChanged, set: () => set(value) }];

export function appSettingsCallsFor(plan: ViewPlan, bridge: AppSettingsBridge): AppSettingCall[] {
  return [
    ...appSettingWhenAsked(plan.click, "the metronome's click was not changed", async (click) => bridge.setClickSound(clickAfter(await bridge.clickSound(), click))),
    ...appSettingWhenAsked(plan.trackHeads, "the track heads were not changed", async (heads) => bridge.setTrackHeads(trackHeadsAfter(await bridge.trackHeads(), heads))),
    ...appSettingWhenAsked(plan.theme, "the theme was not changed", (theme) => bridge.setTheme(theme)),
  ];
}
