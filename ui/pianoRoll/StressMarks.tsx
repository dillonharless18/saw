import { noteKey } from "../bridge";
import { nextOnClick, type StressMark } from "../model/stressMarks";
import { splitShown } from "../model/wordStress/splits";
import { noteRect, type Viewport } from "./geometry";

export interface StressMarksProps {
  marks: readonly StressMark[];
  viewport: Viewport;
  gutter: number;
  onMark(mark: StressMark): void;
}

const MARK_SIZE = 14;

const GLYPH = { primary: "´", secondary: "`", unstressed: "˘", unknown: "?" } as const;

const STRESS_WORD = { primary: "strong", secondary: "a bit hard", unstressed: "weak" } as const;

const CLICK_MAKES = { primary: "the word's strong syllable", secondary: "a bit hard", unstressed: "weak" } as const;

const LEGEND = `Marks: ${GLYPH.primary} ${STRESS_WORD.primary}, ${GLYPH.secondary} ${STRESS_WORD.secondary}, ${GLYPH.unstressed} ${STRESS_WORD.unstressed}`;

const stressOf = (mark: StressMark) => mark.stress ?? "unknown";

const stressWorded = (mark: StressMark) => {
  if (mark.splitNotSung) return `typed as ${splitShown(mark.splitNotSung)}, ${mark.splitNotSung.length} syllables, not the ${mark.syllablesSung} notes it is sung on`;
  if (mark.stress) return STRESS_WORD[mark.stress];
  return mark.answered ? `its stresses don't fit its ${mark.syllablesSung} notes` : "not known";
};

const named = (mark: StressMark) =>
  `Stress of "${mark.word}", syllable ${mark.syllable + 1} of ${mark.syllablesSung}: ${stressWorded(mark)}${mark.yours ? ", as you marked it" : ""}`;

const told = (mark: StressMark) => {
  if (mark.splitNotSung) return "Change its syllables, or take them from the notes, under Lyrics in the chat";
  return `Click to make it ${CLICK_MAKES[nextOnClick(mark.stress)]}`;
};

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
            className={`stress-mark is-${stressOf(mark)}${mark.yours ? " is-yours" : ""}`}
            aria-label={named(mark)}
            title={`${named(mark)}. ${told(mark)}. ${LEGEND}.`}
            disabled={mark.splitNotSung !== null}
            onClick={() => onMark(mark)}
            style={{ left: gutter + x, top: y - MARK_SIZE, width: MARK_SIZE, height: MARK_SIZE }}
          >
            {GLYPH[stressOf(mark)]}
          </button>
        );
      })}
    </>
  );
}
