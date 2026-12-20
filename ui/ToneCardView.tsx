import { useState } from "react";

import type { DrumsReading } from "./bridge";
import { LENSES } from "./model/lenses";
import { brightnessWords, DRUM_BANDS, drumsShown, exampleNames, firstChoices, lensPicked, loudnessWords, percentOf, type Ticked, type ToneCard, type ToneChoices, type ToneRow } from "./model/tone";

export interface ToneCardViewProps {
  readonly card: ToneCard;
  readonly accepting: boolean;
  readonly onAccept: (choices: ToneChoices) => void;
  readonly onDismiss: () => void;
}

interface ChoiceRowProps {
  readonly name: string;
  readonly row: ToneRow<unknown>;
  readonly ticked: Ticked;
  readonly onChange: (ticked: Ticked) => void;
}

function ChoiceRow({ name, row, ticked, onChange }: ChoiceRowProps) {
  if (row.choices.length === 0) {
    return (
      <div className="tone-row">
        <span className="tone-row-name">{name}</span>
        <span className="muted">None read</span>
      </div>
    );
  }
  const only = row.choices.length === 1;
  return (
    <fieldset className="tone-row">
      <label className="tone-row-name">
        <input
          type="checkbox"
          aria-label={`Set the ${name.toLowerCase()}`}
          checked={ticked.ticked}
          disabled={ticked.chosen === null}
          onChange={(event) => onChange({ ...ticked, ticked: event.target.checked })}
        />{" "}
        {name}
      </label>
      {only ? (
        <span>{row.choices[0].words}</span>
      ) : (
        <span className="tone-choices" role="radiogroup" aria-label={`${name} choices`}>
          {row.choices.map((choice, at) => (
            <label key={choice.words}>
              <input type="radio" name={name} checked={ticked.chosen === at} onChange={() => onChange({ ticked: true, chosen: at })} /> {choice.words}
            </label>
          ))}
        </span>
      )}
      {!only && ticked.chosen === null && <span className="muted">The examples tie: pick one to set it.</span>}
    </fieldset>
  );
}

function DrumHabits({ drums }: { readonly drums: DrumsReading | null }) {
  if (drums === null) return <span className="muted">None read</span>;
  return (
    <table className="tone-drums" aria-label="Drum habits">
      <tbody>
        {DRUM_BANDS.map(({ band, label }) => (
          <tr key={band}>
            <th scope="row">{label}</th>
            {drums[band].map(({ share, faint }, step) => (
              <td
                key={step}
                className={faint ? "faint" : undefined}
                title={`Step ${step + 1}: ${percentOf(share)} % of bars`}
                style={{ opacity: 0.12 + 0.88 * share }}
              />
            ))}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

export function ToneCardView({ card, accepting, onAccept, onDismiss }: ToneCardViewProps) {
  const [choices, setChoices] = useState<ToneChoices>(() => firstChoices(card));
  const loudness = loudnessWords(card.reading);
  const brightness = brightnessWords(card.reading);
  return (
    <section className="tone-card" aria-label="The tone">
      <h2>The tone</h2>
      <ul className="tone-examples" aria-label="Examples">
        {exampleNames(card).map((name) => (
          <li key={name}>{name}</li>
        ))}
      </ul>
      <ChoiceRow name="Tempo" row={card.tempo} ticked={choices.tempo} onChange={(tempo) => setChoices((now) => ({ ...now, tempo }))} />
      <ChoiceRow name="Key" row={card.key} ticked={choices.key} onChange={(key) => setChoices((now) => ({ ...now, key }))} />
      <ChoiceRow name="Swing" row={card.swing} ticked={choices.swing} onChange={(swing) => setChoices((now) => ({ ...now, swing }))} />
      <div className="tone-row">
        <label className="tone-row-name">
          <input
            type="checkbox"
            aria-label="Set the lens"
            checked={choices.lens.ticked}
            disabled={choices.lens.id === null}
            onChange={(event) => {
              const ticked = event.target.checked;
              setChoices((now) => ({ ...now, lens: { ...now.lens, ticked } }));
            }}
          />{" "}
          Lens
        </label>
        <select
          aria-label="Lens"
          value={choices.lens.id ?? ""}
          onChange={(event) => {
            const lens = lensPicked(event.target.value);
            setChoices((now) => ({ ...now, lens }));
          }}
        >
          <option value="">Keep the project's lens</option>
          {LENSES.map((lens) => (
            <option key={lens.id} value={lens.id}>
              {lens.name}
            </option>
          ))}
        </select>
      </div>
      <div className="tone-row">
        <span className="tone-row-name">Drum habits</span>
        <DrumHabits drums={drumsShown(card.reading, choices.tempo.chosen)} />
      </div>
      <div className="tone-row">
        <span className="tone-row-name">Loudness</span>
        <span>{loudness ?? "None read"}</span>
      </div>
      <div className="tone-row">
        <span className="tone-row-name">Brightness</span>
        <span>{brightness ?? "None read"}</span>
      </div>
      <p className="muted">Accepting sets the ticked rows and keeps these measurements with the project, never the files or their names. One Undo takes it all back.</p>
      <div className="tone-buttons">
        <button type="button" disabled={accepting} onClick={() => onAccept(choices)}>
          Accept
        </button>
        <button type="button" className="quiet" onClick={onDismiss}>
          Dismiss
        </button>
      </div>
    </section>
  );
}
