import { useEffect, useState } from "react";

import type { Bridge } from "./bridge";
import { messageOf } from "./errors";
import { TRACK_HEADS_ALL_SHOWN, type TrackHeads } from "./trackHeads";

export type TrackHeadsBridge = Pick<Bridge, "trackHeads" | "onTrackHeads">;

export function useTrackHeads(bridge: TrackHeadsBridge): TrackHeads {
  const [heads, setHeads] = useState<TrackHeads>(TRACK_HEADS_ALL_SHOWN);
  useEffect(() => {
    let heard = false;
    const stop = bridge.onTrackHeads((now) => {
      heard = true;
      setHeads(now);
    });
    bridge.trackHeads().then(
      (kept) => {
        if (!heard) setHeads(kept);
      },
      (why: unknown) => console.error(`could not read which parts the track heads show: ${messageOf(why)}`),
    );
    return stop;
  }, [bridge]);
  return heads;
}
