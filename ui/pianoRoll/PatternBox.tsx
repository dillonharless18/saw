import { useState } from "react";

import { isComposing } from "../keyPress";
import { DRUM_PATTERNS, PATTERN_IDS, type PatternId } from "../model/drumPatterns/patterns";
import { barsTyped, type BarsChosen } from "./patternBars";

export interface PatternChosen extends BarsChosen {
  pattern: PatternId;
}

export interface PatternBoxProps {
  pattern: PatternId;
  bars: BarsChosen;
  songBars: number;
  onWrite(chosen: PatternChosen): void;
  onClose(): void;
}

function hint(pattern: PatternId, bars: BarsChosen | null, songBars: number): string {
  if (bars === null) return `Pick bars 1 to ${songBars}, the first no later than the last.`;
  const { summary, source } = DRUM_PATTERNS[pattern];
  return `${summary} From ${source}; the pads it plays are replaced in those bars.`;
}

export function PatternBox({ pattern, bars, songBars, onWrite, onClose }: PatternBoxProps) {
  const [chosen, setChosen] = useState<PatternId>(pattern);
  const [from, setFrom] = useState(String(bars.startBar));
  const [to, setTo] = useState(String(bars.endBar));
  const typed = barsTyped(from, to, songBars);
  const write = () => {
    if (typed) onWrite({ pattern: chosen, ...typed });
  };
  const onKeyDown = (event: React.KeyboardEvent) => {
    if (isComposing(event)) return;
    if (event.key === "Enter") write();
    else if (event.key === "Escape") onClose();
  };
  return (
    <div className="swing-box" role="dialog" aria-label="Drum pattern" onKeyDown={onKeyDown}>
      <label>
        Pattern{" "}
        <select aria-label="Pattern" autoFocus value={chosen} onChange={(event) => setChosen(event.target.value as PatternId)}>
          {PATTERN_IDS.map((id) => (
            <option key={id} value={id}>
              {DRUM_PATTERNS[id].name}
            </option>
          ))}
        </select>
      </label>
      <label>
        bars <input aria-label="From bar" inputMode="numeric" size={3} value={from} onFocus={(event) => event.currentTarget.select()} onChange={(event) => setFrom(event.target.value)} />
      </label>
      <label>
        to <input aria-label="To bar" inputMode="numeric" size={3} value={to} onFocus={(event) => event.currentTarget.select()} onChange={(event) => setTo(event.target.value)} />
      </label>
      <span className="swing-hint">{hint(chosen, typed, songBars)}</span>
      <button type="button" disabled={!typed} onClick={write}>
        Write
      </button>
      <button type="button" onClick={onClose}>
        Cancel
      </button>
    </div>
  );
}
