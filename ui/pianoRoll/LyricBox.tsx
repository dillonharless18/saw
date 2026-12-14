import { useRef, useState } from "react";

import type { NoteView } from "../bridge";
import { isComposing } from "../keyPress";
import type { Rect } from "./geometry";
import { withinLyricBytes, type LyricWay } from "./lyricEditing";
import { pitchName } from "./noteText";

export type LyricThen = "close" | LyricWay;

export interface LyricBoxProps {
  note: NoteView;
  at: Rect;
  onDone(typed: string | null, then: LyricThen): void;
}

const SMALLEST_BOX = { width: 72, height: 20 };

export function LyricBox({ note, at, onDone }: LyricBoxProps) {
  const [draft, setDraft] = useState(note.lyric);
  const over = useRef(false);
  const finish = (typed: string | null, then: LyricThen) => {
    if (over.current) return;
    over.current = true;
    onDone(typed, then);
  };
  return (
    <input
      className="lyric-box"
      aria-label={`Lyric of the ${pitchName(note.pitch)}`}
      autoFocus
      spellCheck={false}
      onFocus={(event) => event.currentTarget.select()}
      value={draft}
      onChange={(event) => setDraft(withinLyricBytes(event.target.value))}
      onBlur={() => finish(draft, "close")}
      onKeyDown={(event) => {
        if (isComposing(event)) return;
        if (event.key === "Enter") finish(draft, "close");
        else if (event.key === "Escape") finish(null, "close");
        else if (event.key === "Tab") {
          event.preventDefault();
          finish(draft, event.shiftKey ? "previous" : "next");
        }
      }}
      style={{
        left: at.x,
        top: at.y,
        width: Math.max(at.width, SMALLEST_BOX.width),
        height: Math.max(at.height, SMALLEST_BOX.height),
      }}
    />
  );
}
