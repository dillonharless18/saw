import { useId, useState, type FormEvent } from "react";
import type { StressOverrides, SyllableSplits } from "../bridge";
import { isOneOf } from "../model/toolRequests";
import { LANGUAGE_NAMES, LANGUAGES, STRESS_IN_WORDS, type Language, type Stress } from "../model/wordStress/port";
import { splitShown, splitTyped, wordSplitTyped, type WordSplitTyped } from "../model/wordStress/splits";
import { languageOffered, wordsMarked, type WordMarked } from "../model/wordStress/wordsMarked";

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

type Refused = { refused: string };

interface TypedSplit<Split> {
  start: string;
  startAgainWhen: string;
  read(typed: string): Split | Refused;
  onRead(split: Split): void;
}

function useTypedSplit<Split extends object>({ start, startAgainWhen, read, onRead }: TypedSplit<Split>) {
  const [typed, setTyped] = useState(start);
  const [refused, setRefused] = useState<string | null>(null);
  const [startedWhen, setStartedWhen] = useState(startAgainWhen);
  if (startedWhen !== startAgainWhen) {
    setStartedWhen(startAgainWhen);
    setTyped(start);
    setRefused(null);
  }
  const submit = (event: FormEvent) => {
    event.preventDefault();
    const split = read(typed);
    setRefused("refused" in split ? split.refused : null);
    if (!("refused" in split)) onRead(split);
  };
  return { typed, setTyped, refused, submit };
}

function SplitField({ entry, onSplit }: { entry: WordMarked; onSplit: StressMarkListProps["onSplit"] }) {
  const kept = entry.syllables ? splitShown(entry.syllables) : "";
  const { typed, setTyped, refused, submit } = useTypedSplit({
    start: kept,
    startAgainWhen: kept,
    read: (text) => splitTyped(entry.word, text),
    onRead: ({ syllables }) => onSplit(entry.language, entry.word, syllables),
  });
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

interface AnyWordSplitFieldProps {
  splits: SyllableSplits;
  language: Language;
  onLanguage(language: Language): void;
  onSplit: StressMarkListProps["onSplit"];
}

function AnyWordSplitField({ splits, language, onLanguage, onSplit }: AnyWordSplitFieldProps) {
  const field = useId();
  const { typed, setTyped, refused, submit } = useTypedSplit<Exclude<WordSplitTyped, Refused>>({
    start: "",
    startAgainWhen: JSON.stringify(splits),
    read: wordSplitTyped,
    onRead: ({ word, syllables }) => onSplit(language, word, syllables),
  });
  return (
    <form className="stress-mark-any-word" aria-label="Type any word's syllables" onSubmit={submit}>
      <label htmlFor={field}>Any word's syllables, split by hyphens</label>
      <div className="stress-mark-split">
        <input id={field} placeholder="to-mor-row" value={typed} onChange={(event) => setTyped(event.target.value)} />
        <select aria-label="The word's language" value={language} onChange={(event) => isOneOf(LANGUAGES, event.target.value) && onLanguage(event.target.value)}>
          {LANGUAGES.map((each) => (
            <option key={each} value={each}>
              {LANGUAGE_NAMES[each]}
            </option>
          ))}
        </select>
        <button type="submit" className="quiet">
          Set
        </button>
      </div>
      {refused && <span role="alert">{refused}</span>}
    </form>
  );
}

export function StressMarkList({ overrides, splits, onClear, onSplit }: StressMarkListProps) {
  const marked = wordsMarked(overrides, splits);
  const [language, setLanguage] = useState(() => languageOffered(marked));
  return (
    <section aria-label="Your stress marks" className="stress-mark-list">
      <h3>Your stress marks</h3>
      <AnyWordSplitField splits={splits} language={language} onLanguage={setLanguage} onSplit={onSplit} />
      {marked.length === 0 ? (
        <p className="lens-note">
          None yet. After Claude checks the words' stress, click the marks over the sung syllables in the piano roll to say how a
          word is said in this song. A word's syllables come from its notes, unless you type them above. Your marks are kept with
          the project and win over the dictionaries.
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
              <SplitField entry={entry} onSplit={onSplit} />
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
