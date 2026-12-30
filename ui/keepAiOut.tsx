import type { TrackView } from "./bridge";
import { clickGivingKeysBack } from "./givingKeysBack";
import { flipsOnASpaceTap } from "./trackMixControls";

export const KEEP_AI_OUT_WORDS = "Keep AI Out";

export const keepAiOutTitle = ({ name, locked }: Pick<TrackView, "name" | "locked">) =>
  locked
    ? `AI keeps out of ${name}: Claude and other AI apps can read it but not change it. Your own edits work as always. Click to let AI back in. ⌘Z takes it back.`
    : `Keep AI out of ${name}: Claude and other AI apps can read it but not change it. Your own edits work as always. ⌘Z takes it back.`;

export const keptOutLine = (name: string) => `AI keeps out of ${name} · your edits work as always`;

export const keptOutOfProposal = (names: readonly string[]) => `You keep AI out of ${names.join(" and ")}: nothing here can be accepted`;

export const keptOutRow = (name: string) => `${name}: AI kept out, stays as it is`;

export const keptOutTakeTitle = (name: string) => `You keep AI out of ${name}, so its part can't be taken. Switch Keep AI Out off on ${name} to take it.`;

export function RobotKeptOut() {
  return (
    <svg className="robot-kept-out" viewBox="0 0 16 16" aria-hidden="true" focusable="false" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round">
      <path d="M8 2.2v2" />
      <circle cx="8" cy="1.8" r="0.6" fill="currentColor" stroke="none" />
      <rect x="3" y="4.4" width="10" height="8" rx="2" />
      <circle cx="6" cy="8" r="0.9" fill="currentColor" stroke="none" />
      <circle cx="10" cy="8" r="0.9" fill="currentColor" stroke="none" />
      <path d="M6.4 10.6h3.2" />
      <path d="M1.8 14.6 14.2 1.6" strokeWidth="1.8" />
    </svg>
  );
}

interface KeepAiOutSwitchProps {
  track: TrackView;
  onFlip(on: boolean): void;
}

export function KeepAiOutSwitch({ track, onFlip }: KeepAiOutSwitchProps) {
  const flip = () => onFlip(!track.locked);
  return (
    <button
      type="button"
      className="quiet track-switch keep-ai-out"
      aria-pressed={track.locked}
      aria-label={`${track.name}: keep AI out`}
      title={keepAiOutTitle(track)}
      onClick={clickGivingKeysBack(flip)}
      onKeyDown={flipsOnASpaceTap(flip)}
    >
      <RobotKeptOut />
    </button>
  );
}

export function KeptOutLine({ track }: { track: TrackView | undefined }) {
  if (!track?.locked) return null;
  return (
    <p className="kept-out-line" role="note">
      <RobotKeptOut />
      {keptOutLine(track.name)}
    </p>
  );
}
