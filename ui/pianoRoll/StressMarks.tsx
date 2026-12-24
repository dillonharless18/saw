import { noteKey } from "../bridge";
import type { KeyboardEvent } from "react";
import { nextOnClick, type MarkReach, type StressMark } from "../model/stressMarks";
import { STRESS_IN_WORDS, type Stress } from "../model/wordStress/port";
import { splitShown } from "../model/wordStress/splits";
import { noteRect, type Viewport } from "./geometry";

export interface StressMarksProps {
  marks: readonly StressMark[];
  viewport: Viewport;
  gutter: number;
  onMark(mark: StressMark, reach: MarkReach): void;
}

const MARK_SIZE = 14;

const GLYPH = { primary: "´", secondary: "`", unstressed: "˘", unknown: "?" } as const;

const LEGEND = `Marks: ${GLYPH.primary} ${STRESS_IN_WORDS.primary}, ${GLYPH.secondary} ${STRESS_IN_WORDS.secondary}, ${GLYPH.unstressed} ${STRESS_IN_WORDS.unstressed}`;

const clickMakes = (next: Stress) => (next === "primary" ? "the word's strong syllable" : STRESS_IN_WORDS[next]);

const stressOf = (mark: StressMark) => mark.stress ?? "unknown";

const stressWorded = (mark: StressMark) => {
  if (mark.splitNotSung) return `typed as ${splitShown(mark.splitNotSung)}, ${mark.splitNotSung.length} syllables, not the ${mark.syllablesSung} notes it is sung on`;
  if (mark.stress) return STRESS_IN_WORDS[mark.stress];
  return mark.answered ? `its stresses don't fit its ${mark.syllablesSung} notes` : "not known";
};

const whose = (mark: StressMark) => {
  if (mark.here) return ", marked here only";
  return mark.yours ? ", as you marked it" : "";
};

const named = (mark: StressMark) => `Stress of "${mark.word}", syllable ${mark.syllable + 1} of ${mark.syllablesSung}: ${stressWorded(mark)}${whose(mark)}`;

const stressForTheSong = (mark: StressMark) => mark.wholeSongStresses?.[mark.syllable] ?? null;

const told = (mark: StressMark) => {
  if (mark.splitNotSung) return "Change its syllables, or take them from the notes, under Lyrics in the chat";
  const here = `⌥-click (or ⌥-Return) to make it ${clickMakes(nextOnClick(mark.stress))} here only`;
  return `Click to make it ${clickMakes(nextOnClick(stressForTheSong(mark)))} for the whole song; ${here}${mark.here ? "; clear it here under Lyrics in the chat" : ""}`;
};

const markClassName = (mark: StressMark) => `stress-mark is-${stressOf(mark)}${mark.yours ? " is-yours" : ""}${mark.here ? " is-here" : ""}`;

const reachOf = (optionHeld: boolean): MarkReach => (optionHeld ? "here" : "song");

const isPressedWithOption = (event: KeyboardEvent) => event.altKey && (event.key === "Enter" || event.key === " ");

const inView = (x: number, viewport: Viewport) => x >= 0 && x < viewport.width;

export function StressMarks({ marks, viewport, gutter, onMark }: StressMarksProps) {
  return (
    <>
      {marks.map((mark) => {
        const { x, y } = noteRect(mark.note, viewport);
        if (!inView(x, viewport) || y < MARK_SIZE) return null;
        return (
          <button
            key={noteKey(mark.note)}
            type="button"
            className={markClassName(mark)}
            aria-label={named(mark)}
            title={`${named(mark)}. ${told(mark)}. ${LEGEND}.`}
            disabled={mark.splitNotSung !== null}
            aria-keyshortcuts="Alt+Enter"
            onClick={(event) => onMark(mark, reachOf(event.altKey))}
            onKeyDown={(event) => {
              if (!isPressedWithOption(event)) return;
              event.preventDefault();
              onMark(mark, "here");
            }}
            style={{ left: gutter + x, top: y - MARK_SIZE, width: MARK_SIZE, height: MARK_SIZE }}
          >
            {GLYPH[stressOf(mark)]}
          </button>
        );
      })}
    </>
  );
}
