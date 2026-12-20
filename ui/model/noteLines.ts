import { lengthName, pitchName, positionText, type Meter } from "../pianoRoll/noteText";
import type { Pitch } from "./voicing/pitches";

const quoted = (lyric: string) => (lyric === "" ? "" : ` "${lyric.replace(/["\\]/g, (found) => `\\${found}`)}"`);

export const lineOf = (startTick: number, played: string, durationTicks: number, velocity: number, meter: Meter, lyric = "") =>
  `${positionText(startTick, meter)} ${played} ${lengthName(durationTicks)} v${velocity}${quoted(lyric)}`;

export const noteLine = (startTick: number, pitch: Pitch, durationTicks: number, velocity: number, meter: Meter, lyric = "") =>
  lineOf(startTick, pitchName(pitch), durationTicks, velocity, meter, lyric);
