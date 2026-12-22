import { useState } from "react";

import type { DrumsReading, LensBlend, ProjectLens } from "./bridge";
import { LENSES, partPicked } from "./model/lenses";
import { grooveFromClaude, lensesBeside, lensFromClaude, type LensAsked } from "./model/lensSuggestion";
import { brightnessWords, cardGroove, DRUM_BANDS, drumsShown, exampleNames, firstChoices, lensPicked, loudnessWords, percentOf, type Ticked, type ToneCard, type ToneChoices, type ToneRow } from "./model/tone";
import { grooveOffer, lensAccepted, lensBase, tonesSaved, toneLensNamed, type GrooveOffer, type GrooveSuggestion, type LensAccepted } from "./model/toneGroove";

export interface ToneCardViewProps {
  readonly card: ToneCard;
  readonly lens: LensAsked;
  readonly saved: readonly LensBlend[];
  readonly projectLens: ProjectLens;
  readonly accepting: boolean;
  readonly onAccept: (choices: ToneChoices, lens: LensAccepted) => void;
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

type LensChoice = ToneChoices["lens"];

interface LensRowProps {
  readonly asked: LensAsked;
  readonly saved: readonly LensBlend[];
  readonly lens: LensChoice;
  readonly onChange: (lens: LensChoice) => void;
}

const LENS_WORDS: Partial<Record<LensAsked["state"], string>> = {
  asking: "Asking Claude for a lens…",
  off: "Claude didn't suggest a lens.",
  failed: "Claude didn't suggest a lens.",
};

function LensRow({ asked, saved, lens, onChange }: LensRowProps) {
  const [allShown, setAllShown] = useState(false);
  const beside = lensesBeside(asked);
  const listShown = beside.length === 0 || allShown || (lens.id !== null && !beside.includes(lens.id));
  const said = asked.state === "suggested" ? asked.suggestion.why : (LENS_WORDS[asked.state] ?? "");
  return (
    <div className="tone-row">
      <label className="tone-row-name">
        <input
          type="checkbox"
          aria-label="Set the lens"
          checked={lens.ticked}
          disabled={lens.id === null}
          onChange={(event) => onChange({ ...lens, ticked: event.target.checked })}
        />{" "}
        Lens
      </label>
      {beside.length > 0 && (
        <span className="tone-choices" role="radiogroup" aria-label="Lens choices">
          {beside.map((id, at) => (
            <label key={id}>
              <input type="radio" name="Lens" checked={lens.id === id} onChange={() => onChange({ ticked: true, id })} /> {toneLensNamed(id)}
              {at === 0 ? ", Claude's suggestion" : ""}
            </label>
          ))}
        </span>
      )}
      {listShown ? (
        <select aria-label="Lens" value={lens.id ?? ""} onChange={(event) => onChange(lensPicked(event.target.value))}>
          <option value="">Keep the project's lens</option>
          {LENSES.map((each) => (
            <option key={each.id} value={each.id}>
              {each.name}
            </option>
          ))}
          {saved.length > 0 && (
            <optgroup label="Your lenses">
              {saved.map((each) => (
                <option key={each.name} value={each.name}>
                  {each.name}
                </option>
              ))}
            </optgroup>
          )}
        </select>
      ) : (
        <button type="button" className="quiet" onClick={() => setAllShown(true)}>
          See all
        </button>
      )}
      {said !== "" && <span className="muted">{said}</span>}
    </div>
  );
}

interface GrooveRowProps {
  readonly groove: GrooveSuggestion | null;
  readonly offer: GrooveOffer;
  readonly ticked: boolean;
  readonly onChange: (ticked: boolean) => void;
}

function GrooveRow({ groove, offer, ticked, onChange }: GrooveRowProps) {
  const lens = groove === null ? undefined : partPicked(groove.part)?.lens;
  if (groove === null || lens === undefined || offer.state === "hidden") return null;
  return (
    <div className="tone-row">
      <label className="tone-row-name">
        <input type="checkbox" checked={ticked && offer.state === "offered"} disabled={offer.state !== "offered"} onChange={(event) => onChange(event.target.checked)} /> Use {lens.name}&apos;s groove &amp; drums
      </label>
      <span className="muted">{groove.why}</span>
      {offer.state === "too big" && <span className="muted">{offer.said}</span>}
    </div>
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

export function ToneCardView({ card, lens, saved, projectLens, accepting, onAccept, onDismiss }: ToneCardViewProps) {
  const [rows, setRows] = useState<ToneChoices>(() => firstChoices(card));
  const [lensByHand, setLensByHand] = useState<LensChoice | null>(null);
  const lensNow = lensByHand ?? lensFromClaude(lens);
  const choices: ToneChoices = { ...rows, lens: lensNow };
  const offered = tonesSaved(saved);
  const groove = cardGroove(card, choices, grooveFromClaude(lens));
  const offer = grooveOffer(lensBase({ lens: lensNow, saved: offered, project: projectLens }), groove);
  const accepted = lensAccepted({ lens: lensNow, grooveTicked: choices.groove, groove, saved: offered, project: projectLens });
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
      <ChoiceRow name="Tempo" row={card.tempo} ticked={choices.tempo} onChange={(tempo) => setRows((now) => ({ ...now, tempo }))} />
      <ChoiceRow name="Key" row={card.key} ticked={choices.key} onChange={(key) => setRows((now) => ({ ...now, key }))} />
      <ChoiceRow name="Swing" row={card.swing} ticked={choices.swing} onChange={(swing) => setRows((now) => ({ ...now, swing }))} />
      <LensRow asked={lens} saved={offered} lens={lensNow} onChange={setLensByHand} />
      <GrooveRow groove={groove} offer={offer} ticked={choices.groove} onChange={(ticked) => setRows((now) => ({ ...now, groove: ticked }))} />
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
        <button type="button" disabled={accepting} onClick={() => onAccept(choices, accepted)}>
          Accept
        </button>
        <button type="button" className="quiet" onClick={onDismiss}>
          Dismiss
        </button>
      </div>
    </section>
  );
}
