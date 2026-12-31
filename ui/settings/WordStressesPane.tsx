import { useEffect, useId, useState, type FormEvent } from "react";

import { isStressListTrouble, type Bridge, type WordStressChange } from "../bridge";
import { messageOf } from "../errors";
import { closingOnEscape } from "../keyPress";
import { AskingFirst } from "../AskingFirst";
import { useKeysBackToOpener, type Dismiss } from "../givingKeysBack";
import { patternOf } from "../model/wordStress/patternShown";
import { isKnown, LANGUAGE_NAMES, LANGUAGES, stressesOfDigits, type Language } from "../model/wordStress/port";
import { notChanged, STRESS_KEY, stressTyped, wordStressTyped } from "../model/wordStress/typedByHand";

export type WordStressesBridge = Pick<Bridge, "wordStressesKept" | "changeWordStresses">;

type Listed = Readonly<Record<string, string>>;

interface Editing {
  word: string;
  draft: string;
}

const counted = (count: number) => `${count} ${count === 1 ? "word" : "words"}`;

export const WHAT_THE_LIST_DOES =
  "How words are stressed in every song's lyric checks: Claude's answers for words SAW's dictionaries don't know, and any you add here. A word here is judged by its stress here, ahead of the dictionaries; a stress mark in a song still comes first.";

export const wordsListed = (listed: Listed): readonly (readonly [string, string])[] => Object.entries(listed).sort(([a], [b]) => a.localeCompare(b));

const patternShown = (digits: string): string => {
  const answer = stressesOfDigits("", digits);
  return patternOf(isKnown(answer) ? answer.stresses : null);
};

const whyOf = (error: unknown): string => (isStressListTrouble(error) ? error.why : messageOf(error));

function StressEdit({ word, editing, onDraft, onSave, onCancel }: { word: string; editing: Editing; onDraft: (draft: string) => void; onSave: (event: FormEvent) => void; onCancel: () => void }) {
  return (
    <form onSubmit={onSave} className="word-stress-edit" onKeyDown={closingOnEscape(onCancel)}>
      <span className="word-stress-word">{word}</span>
      <input aria-label={`Stress of "${word}"`} value={editing.draft} onChange={(event) => onDraft(event.target.value)} autoFocus />
      <button type="submit" className="primary">
        Save
      </button>
      <button type="button" onClick={onCancel}>
        Cancel
      </button>
    </form>
  );
}

export const removeStressQuestion = (word: string, language: Language) =>
  `Remove "${word}" from the ${LANGUAGE_NAMES[language]} list? Lyric checks will ask Claude about it again.`;

function StressShown({ word, digits, language, onChange, onRemove }: { word: string; digits: string; language: Language; onChange: () => void; onRemove: () => void }) {
  const [asking, setAsking] = useState(false);
  const question = useKeysBackToOpener(() => setAsking(false));
  if (asking) {
    return (
      <AskingFirst
        label={`Remove "${word}"?`}
        question={removeStressQuestion(word, language)}
        shape={{ above: true }}
        className="settings-asking"
        act="Remove"
        onAct={onRemove}
        keep="Keep it"
        onKeep={question.dismiss}
      />
    );
  }
  return (
    <>
      <span className="word-stress-word">{word}</span>
      <span className="word-stress-pattern">{patternShown(digits)}</span>
      <button type="button" aria-label={`Change the stress of "${word}"`} onClick={onChange}>
        Change
      </button>
      <button ref={question.opener} type="button" aria-label={`Remove "${word}"…`} onClick={() => setAsking(true)}>
        Remove…
      </button>
    </>
  );
}

function AddWord({ language, onAdd }: { language: Language; onAdd: (word: string, stresses: string) => Promise<boolean> }) {
  const [word, setWord] = useState("");
  const [stresses, setStresses] = useState("");
  const key = useId();
  const emptied = () => {
    setWord("");
    setStresses("");
  };
  const add = (event: FormEvent) => {
    event.preventDefault();
    void onAdd(word, stresses).then((added) => {
      if (added) emptied();
    });
  };
  const somethingTyped = word !== "" || stresses !== "";
  return (
    <form onSubmit={add} className="word-stress-add" aria-describedby={key} onKeyDown={somethingTyped ? closingOnEscape(emptied) : undefined}>
      <input aria-label={`${LANGUAGE_NAMES[language]} word to add`} placeholder="Word" value={word} onChange={(event) => setWord(event.target.value)} />
      <input aria-label={`Stress of the ${LANGUAGE_NAMES[language]} word to add`} placeholder="010" value={stresses} onChange={(event) => setStresses(event.target.value)} />
      <button type="submit">Add</button>
      <p id={key} className="settings-hint">
        {STRESS_KEY}
      </p>
    </form>
  );
}

function AskingToClear({ language, count, onClear, onCancel }: { language: Language; count: number; onClear: () => void; onCancel: Dismiss }) {
  return (
    <AskingFirst
      label={`Clear the ${LANGUAGE_NAMES[language]} list`}
      question={`Clear all ${counted(count)} from the ${LANGUAGE_NAMES[language]} list? Lyric checks will ask Claude about them again. This cannot be undone.`}
      shape={{ above: true }}
      className="settings-asking"
      act="Clear"
      onAct={onClear}
      keep="Cancel"
      onKeep={onCancel}
    />
  );
}

function LanguageList({ language, bridge }: { language: Language; bridge: WordStressesBridge }) {
  const [kept, setKept] = useState<Listed | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const [editing, setEditing] = useState<Editing | null>(null);
  const [clearing, setClearing] = useState(false);
  const clearQuestion = useKeysBackToOpener(() => setClearing(false));
  const name = LANGUAGE_NAMES[language];

  useEffect(() => {
    bridge.wordStressesKept(language).then(setKept, (why: unknown) => setFailed(whyOf(why)));
  }, [bridge, language]);

  const change = (asked: WordStressChange): Promise<boolean> =>
    bridge.changeWordStresses(language, asked).then(
      (now) => {
        setKept(now);
        setFailed(null);
        setEditing(null);
        setClearing(false);
        return true;
      },
      (why: unknown) => {
        setFailed(notChanged(whyOf(why)));
        return false;
      },
    );

  const refused = (why: string) => {
    setFailed(notChanged(why));
    return Promise.resolve(false);
  };

  const add = (word: string, stresses: string) => {
    const typed = wordStressTyped(word, stresses);
    return "refused" in typed ? refused(typed.refused) : change({ action: "set", ...typed });
  };

  const save = (event: FormEvent) => {
    event.preventDefault();
    if (editing === null) return;
    const typed = stressTyped(editing.draft);
    void ("refused" in typed ? refused(typed.refused) : change({ action: "set", word: editing.word, stresses: typed.stresses }));
  };

  const words = kept === null ? [] : wordsListed(kept);

  return (
    <section aria-label={`${name} word stresses`} className="settings-group settings-kept">
      <h3>{name}</h3>
      {kept !== null && <p className="settings-hint">{words.length === 0 ? "Nothing yet." : counted(words.length)}</p>}
      {kept !== null && <AddWord language={language} onAdd={add} />}
      {words.length > 0 && (
        <ul className="word-stress-list">
          {words.map(([word, digits]) => (
            <li key={word}>
              {editing?.word === word ? (
                <StressEdit word={word} editing={editing} onDraft={(draft) => setEditing({ word, draft })} onSave={save} onCancel={() => setEditing(null)} />
              ) : (
                <StressShown word={word} digits={digits} language={language} onChange={() => setEditing({ word, draft: digits })} onRemove={() => void change({ action: "remove", word })} />
              )}
            </li>
          ))}
        </ul>
      )}
      {words.length > 0 && !clearing && (
        <button ref={clearQuestion.opener} type="button" onClick={() => setClearing(true)}>
          Clear {name} List…
        </button>
      )}
      {clearing && <AskingToClear language={language} count={words.length} onClear={() => void change({ action: "clear" })} onCancel={clearQuestion.dismiss} />}
      {failed !== null && <p role="alert">{failed}</p>}
    </section>
  );
}

export function WordStressesPane({ bridge }: { bridge: WordStressesBridge }) {
  return (
    <>
      <div className="settings-group">
        <p className="settings-hint">{WHAT_THE_LIST_DOES}</p>
      </div>
      {LANGUAGES.map((language) => (
        <LanguageList key={language} language={language} bridge={bridge} />
      ))}
    </>
  );
}
