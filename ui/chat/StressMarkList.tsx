import type { StressOverrides } from "../bridge";
import { overridesListed, type ListedOverride } from "../model/wordStress/overrides";
import { isOneOf } from "../model/toolRequests";
import { LANGUAGE_NAMES, LANGUAGES } from "../model/wordStress/port";

export interface StressMarkListProps {
  overrides: StressOverrides;
  onClear(language: string, word: string): void;
}

const STRESS_SHOWN = { primary: "STRONG", secondary: "second", unstressed: "weak" } as const;

const patternOf = ({ stresses }: ListedOverride) => stresses.map((stress) => STRESS_SHOWN[stress]).join(" · ");

const languageNamed = (language: string) => (isOneOf(LANGUAGES, language) ? LANGUAGE_NAMES[language] : language);

export function StressMarkList({ overrides, onClear }: StressMarkListProps) {
  const marks = overridesListed(overrides);
  return (
    <section aria-label="Your stress marks" className="stress-mark-list">
      <h3>Your stress marks</h3>
      {marks.length === 0 ? (
        <p className="lens-note">
          None yet. After Claude checks the words' stress, click the marks over the sung syllables in the piano roll to say how a
          word is said in this song. Your marks are kept with the project and win over the dictionaries.
        </p>
      ) : (
        <ul aria-label="Every stress mark" className="lyrics-list">
          {marks.map((mark) => (
            <li key={`${mark.language} ${mark.word}`}>
              <span>
                {mark.word} ({languageNamed(mark.language)}): {patternOf(mark)}
              </span>{" "}
              <button type="button" className="quiet" aria-label={`Clear the mark on "${mark.word}"`} onClick={() => onClear(mark.language, mark.word)}>
                Clear
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
