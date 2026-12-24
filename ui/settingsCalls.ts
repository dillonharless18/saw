import type { Bridge, ProjectView } from "./bridge";
import { clickAfter, type ClickAsked } from "./settings/click";
import { paneWidthsAfter } from "./paneSizes";
import { stripKept, stripShowing } from "./strip/stripChoice";
import { trackHeadsAfter } from "./trackHeads";
import type { LayoutAsked, ViewPlan } from "./viewChange";

type SettingsCall = (now: ProjectView) => Promise<ProjectView>;

export type SettingsBridge = Pick<
  Bridge,
  "applyLayout" | "saveLayoutAs" | "updateLayout" | "deleteLayout" | "setOthersShown" | "setRecordInput" | "setKeySnap" | "setMetronome" | "setCountIn" | "setRecordSnap" | "setClipsShown" | "setSoundMenus" | "setGrid" | "setToolbarHidden" | "setTrackHeads" | "setPaneWidths" | "setSongMapHeight" | "setTrackSetting"
>;

const whenAsked = <T>(value: T | null, set: (value: T, now: ProjectView) => Promise<ProjectView>): SettingsCall[] =>
  value === null ? [] : [(now) => set(value, now)];

const keepingTheView = (done: Promise<void>, now: ProjectView) => done.then(() => now);

const LAYOUT_CALLS: Record<Exclude<LayoutAsked["action"], "apply">, (bridge: SettingsBridge, name: string, now: ProjectView) => Promise<ProjectView>> = {
  save: (bridge, name, now) => keepingTheView(bridge.saveLayoutAs(name), now),
  update: (bridge, name, now) => keepingTheView(bridge.updateLayout(name), now),
  delete: (bridge, name, now) => keepingTheView(bridge.deleteLayout(name), now),
};

const appliedFirst = (layout: LayoutAsked | null) => (layout?.action === "apply" ? layout.name : null);

const keptLast = (layout: LayoutAsked | null) => (layout === null || layout.action === "apply" ? null : { ...layout, action: layout.action });

export function settingsCallsFor(plan: ViewPlan, bridge: SettingsBridge): SettingsCall[] {
  return [
    ...whenAsked(appliedFirst(plan.layout), (name) => bridge.applyLayout(name)),
    ...whenAsked(plan.othersShown, (shown) => bridge.setOthersShown(shown)),
    ...whenAsked(plan.recordInput, (input) => bridge.setRecordInput(input)),
    ...whenAsked(plan.keySnap, (on) => bridge.setKeySnap(on)),
    ...whenAsked(plan.metronome, (on) => bridge.setMetronome(on)),
    ...whenAsked(plan.countIn, (on) => bridge.setCountIn(on)),
    ...whenAsked(plan.recordSnap, (on) => bridge.setRecordSnap(on)),
    ...whenAsked(plan.clipsShown, (shown) => bridge.setClipsShown(shown)),
    ...whenAsked(plan.soundMenus, (shown) => bridge.setSoundMenus(shown)),
    ...whenAsked(plan.gridTicks, (ticks) => bridge.setGrid(ticks)),
    ...whenAsked(plan.toolbarHidden, (hidden) => bridge.setToolbarHidden(hidden)),
    ...whenAsked(plan.trackHeads, (heads, now) => bridge.setTrackHeads(trackHeadsAfter(now.trackHeads, heads))),
    ...whenAsked(plan.paneWidths, (asked, now) => bridge.setPaneWidths(paneWidthsAfter(now.paneWidths, asked))),
    ...whenAsked(plan.songMapHeight, (height) => bridge.setSongMapHeight(height)),
    ...plan.settings.map(({ trackId, setting }) => () => bridge.setTrackSetting(trackId, setting)),
    ...whenAsked(keptLast(plan.layout), ({ name, action }, now) => LAYOUT_CALLS[action](bridge, name, now)),
  ];
}

export interface AppSettingCall {
  notChanged: string;
  set: () => Promise<void>;
}

export type AppSettingsBridge = Pick<Bridge, "clickSound" | "setClickSound" | "setTheme" | "setColourTheme" | "setStrip">;

const appSettingWhenAsked = <T>(value: T | null, notChanged: string, set: (value: T) => Promise<void>): AppSettingCall[] =>
  value === null ? [] : [{ notChanged, set: () => set(value) }];

const setClickParts = (bridge: AppSettingsBridge) => async (click: ClickAsked) => bridge.setClickSound(clickAfter(await bridge.clickSound(), click));

export function appSettingsCallsFor(plan: ViewPlan, bridge: AppSettingsBridge): AppSettingCall[] {
  return [
    ...appSettingWhenAsked(plan.click, "the metronome's click was not changed", setClickParts(bridge)),
    ...appSettingWhenAsked(plan.theme, "the brightness was not changed", (theme) => bridge.setTheme(theme)),
    ...appSettingWhenAsked(plan.colours, "the colours were not changed", ({ keep }) => bridge.setColourTheme(keep)),
    ...appSettingWhenAsked(plan.strip, "the strip was not changed", (strip) => bridge.setStrip(stripKept(stripShowing(strip)))),
  ];
}
