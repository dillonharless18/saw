import { useEffect, useRef } from "react";

import type { Bridge, ProjectView, Sound, TrackId, TrackSetting } from "../bridge";
import { messageOf } from "../errors";
import { flippedPart, TRACK_HEADS_ALL_SHOWN, type TrackHeads } from "../trackHeads";
import { trackMenuAction, trackMenuLook, type TrackMenuAction, type TrackMenuChoice, type TrackMenuLook } from "../trackMenuBar";
import type { LatestRef, SetNotice } from "./appShell";

const TRACK_HEADS_NOT_CHANGED = "Could not change the track heads";

export interface TrackMenuDoes {
  readonly addTrack: (sound: Sound) => void;
  readonly newBus: () => Promise<unknown>;
  readonly duplicateTrack: (trackId: TrackId) => void;
  readonly deleteTrack: (trackId: TrackId) => void;
  readonly setTrackSetting: (trackId: TrackId, setting: TrackSetting) => Promise<void>;
}

export interface TrackMenusShell {
  readonly bridge: Bridge;
  readonly whole: ProjectView | null;
  readonly shownTrack: TrackId | null;
  readonly latest: LatestRef;
  readonly does: TrackMenuDoes;
  readonly setWhole: (sent: ProjectView) => void;
  readonly setNotice: SetNotice;
}

export const ticksAsTheTrackHasIt = (choice: TrackMenuChoice) => choice.type === "shownOnOthers" || choice.type === "showsOthers";

export function useTrackMenus({ bridge, whole, shownTrack, latest, does, setWhole, setNotice }: TrackMenusShell) {
  const trackMenu = JSON.stringify(trackMenuLook(whole, shownTrack));
  useEffect(() => {
    const look = JSON.parse(trackMenu) as TrackMenuLook;
    bridge.showTrackMenu(look).catch((why: unknown) => console.error(`The Track menu could not be updated: ${messageOf(why)}`));
  }, [bridge, trackMenu]);
  const doTrackMenuAction = useRef(async (_: TrackMenuAction | null) => {});
  const { addTrack, newBus, duplicateTrack, deleteTrack, setTrackSetting } = does;
  doTrackMenuAction.current = async (action) => {
    if (action?.type === "addTrack") addTrack(action.sound);
    if (action?.type === "newBus") await newBus();
    if (action?.type === "duplicateTrack") duplicateTrack(action.trackId);
    if (action?.type === "deleteTrack") deleteTrack(action.trackId);
    if (action?.type === "trackSetting") await setTrackSetting(action.trackId, action.setting);
  };
  useEffect(
    () =>
      bridge.onTrackMenuChosen((choice) => {
        const tickedAsTheTrackHasIt = () => bridge.showTrackMenu(trackMenuLook(latest.current.whole, latest.current.shownTrack));
        const done = doTrackMenuAction.current(trackMenuAction(choice, latest.current.whole, latest.current.shownTrack));
        if (ticksAsTheTrackHasIt(choice))
          void done.then(tickedAsTheTrackHasIt).catch((why: unknown) => console.error(`The Track menu could not be ticked: ${messageOf(why)}`));
      }),
    [bridge],
  );

  const trackHeads = whole?.trackHeads ?? TRACK_HEADS_ALL_SHOWN;
  useEffect(() => {
    bridge.tickTrackHeads(trackHeads).catch((why: unknown) => console.error(`View ▸ Track Heads could not be ticked: ${messageOf(why)}`));
  }, [bridge, trackHeads.pan, trackHeads.send, trackHeads.notesBehind]);
  const headsAsked = useRef<TrackHeads | null>(null);
  useEffect(
    () =>
      bridge.onTrackHeadChosen((part) => {
        const now = headsAsked.current ?? latest.current.whole?.trackHeads;
        const tickAsShown = () => bridge.tickTrackHeads(latest.current.whole?.trackHeads ?? TRACK_HEADS_ALL_SHOWN);
        if (!now) return void tickAsShown();
        const asked = flippedPart(now, part);
        headsAsked.current = asked;
        void bridge
          .setTrackHeads(asked)
          .then(setWhole)
          .catch((error: unknown) => {
            setNotice(`${TRACK_HEADS_NOT_CHANGED}: ${messageOf(error)}`);
            return tickAsShown();
          })
          .finally(() => {
            if (headsAsked.current === asked) headsAsked.current = null;
          });
      }),
    [bridge],
  );

  return trackHeads;
}
