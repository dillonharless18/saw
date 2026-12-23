import type { PadView } from "../bridge";

export const THIRTEEN_PADS: PadView[] = [
  { name: "kick", pitch: 36 },
  { name: "rim", pitch: 37 },
  { name: "snare", pitch: 38 },
  { name: "clap", pitch: 39 },
  { name: "low tom", pitch: 45 },
  { name: "mid tom", pitch: 47 },
  { name: "high tom", pitch: 50 },
  { name: "closed hat", pitch: 42 },
  { name: "open hat", pitch: 46 },
  { name: "crash", pitch: 49 },
  { name: "ride", pitch: 51 },
  { name: "china", pitch: 52 },
  { name: "splash", pitch: 55 },
];

const TEN_MORE_PADS: PadView[] = Array.from({ length: 10 }, (_, place) => ({ name: `perc ${place + 1}`, pitch: 60 + place }));

export const TWENTY_THREE_PADS: PadView[] = [...THIRTEEN_PADS, ...TEN_MORE_PADS];
