import { useState, type FormEvent } from "react";
import type { StressOverrides, SyllableSplits } from "../bridge";
import { isOneOf } from "../model/toolRequests";
import { LANGUAGE_NAMES, LANGUAGES, STRESS_IN_WORDS, type Stress } from "../model/wordStress/port";
import { splitShown, splitTyped } from "../model/wordStress/splits";
import { wordsMarked, type WordMarked } from "../model/wordStress/wordsMarked";

export interface StressMarkListProps {
  overrides: StressOverrides;
  splits: SyllableSplits;
  onClear(language: string, word: string): void;
  onSplit(language: string, word: string, syllables: string): void;
}

const stressShown = (stress: Stress) => (stress === "primary" ? STRESS_IN_WORDS.primary.toUpperCase() : STRESS_IN_WORDS[stress]);

const patternOf = (stresses: readonly Stress[] | null) => (stresses ? stresses.map((stress) => stressShown(stress)).join(" · ") : "no stress mark");

const syllablesShown = (syllables: readonly string[] | null) => (syllables ? `syllables typed ${splitShown(syllables)}` : "syllables from the notes");

const languageNamed = (language: string) => (isOneOf(LANGUAGES, language) ? LANGUAGE_NAMES[language] : language);

function SplitField({ entry, onSplit }: { entry: WordMarked; onSplit: StressMarkListProps["onSplit"] }) {
  const [typed, setTyped] = useState(entry.syllables ? splitShown(entry.syllables) : "");
  const [refused, setRefused] = useState<string | null>(null);
  const submit = (event: FormEvent) => {
    event.preventDefault();
    const split = splitTyped(entry.word, typed);
    setRefused("refused" in split ? split.refused : null);
    if ("syllables" in split) onSplit(entry.language, entry.word, split.syllables);
  };
  return (
    <form className="stress-mark-split" onSubmit={submit}>
      <input
        aria-label={`Syllables of "${entry.word}", split by hyphens`}
        placeholder="to-mor-row"
        value={typed}
        onChange={(event) => setTyped(event.target.value)}
      />
      <button type="submit" className="quiet" aria-label={`Type the syllables of "${entry.word}"`}>
        Set
      </button>
      {entry.syllables && (
        <button type="button" className="quiet" aria-label={`Take the syllables of "${entry.word}" from the notes`} onClick={() => onSplit(entry.language, entry.word, "")}>
          From the notes
        </button>
      )}
      {refused && <span role="alert">{refused}</span>}
    </form>
  );
}

export function StressMarkList({ overrides, splits, onClear, onSplit }: StressMarkListProps) {
  const marked = wordsMarked(overrides, splits);
  return (
    <section aria-label="Your stress marks" className="stress-mark-list">
      <h3>Your stress marks</h3>
      {marked.length === 0 ? (
        <p className="lens-note">
          None yet. After Claude checks the words' stress, click the marks over the sung syllables in the piano roll to say how a
          word is said in this song. A marked word's syllables come from its notes; you can type them here instead. Your marks are
          kept with the project and win over the dictionaries.
        </p>
      ) : (
        <ul aria-label="Every stress mark" className="lyrics-list">
          {marked.map((entry) => (
            <li key={`${entry.language} ${entry.word}`}>
              <span>
                {entry.word} ({languageNamed(entry.language)}): {patternOf(entry.stresses)}; {syllablesShown(entry.syllables)}
              </span>{" "}
              {entry.stresses && (
                <button type="button" className="quiet" aria-label={`Clear the mark on "${entry.word}"`} onClick={() => onClear(entry.language, entry.word)}>
                  Clear
                </button>
              )}
              <SplitField key={entry.syllables ? splitShown(entry.syllables) : ""} entry={entry} onSplit={onSplit} />
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
