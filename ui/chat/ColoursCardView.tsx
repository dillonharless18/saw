import { useState } from "react";

import { clickGivingKeysBack, useKeysBackToOpener } from "../givingKeysBack";
import { ColourThemeNameForm } from "../settings/ColourThemeNameForm";
import { coloursCardShows, type ColoursCard, type ColoursCardShows } from "./coloursCards";
import type { ColoursCardsShown } from "./useColoursCards";

const SETTLED: Record<Exclude<ColoursCardShows, "buttons" | "saved">, string> = {
  busy: "Changing the colours…",
  kept: "Kept.",
  putBack: "The colours before are back.",
  changedSince: "The colours have changed since.",
};

export function ColoursCards({ ids, shown }: { ids: readonly number[] | undefined; shown: ColoursCardsShown }) {
  return ids?.map((id) => {
    const card = shown.cards.get(id);
    return card && <ColoursCardView key={id} id={id} card={card} shown={shown} />;
  });
}

function ColoursCardView({ id, card, shown }: { id: number; card: ColoursCard; shown: ColoursCardsShown }) {
  const [naming, setNaming] = useState(false);
  const saving = useKeysBackToOpener(() => setNaming(false));
  const shows = coloursCardShows(card, shown.keptNow);
  const { name, made } = card.changed;
  const { state } = card;
  return (
    <div role="group" aria-label={`Colours changed: ${name}`} className="question-card colours-card">
      <p>
        <strong>Colours changed · {name}</strong>
      </p>
      <p className="muted small">Kept for SAW as a whole.</p>
      {state.now === "open" && state.why !== null && (
        <p role="alert" className="small">
          {state.why}
        </p>
      )}
      {shows === "buttons" && !naming && (
        <div className="proposal-actions">
          <button type="button" className="primary" onClick={clickGivingKeysBack(() => shown.keep(id))}>
            Keep
          </button>
          <button type="button" onClick={clickGivingKeysBack(() => shown.putBack(id))}>
            Put the old one back
          </button>
          {made && (
            <button ref={saving.opener} type="button" onClick={() => setNaming(true)}>
              Save as…
            </button>
          )}
        </div>
      )}
      {shows === "buttons" && naming && (
        <ColourThemeNameForm label="Name for this colour theme" start={shown.nameToStart(name)} submit="Save" onName={(chosen) => shown.saveAs(id, chosen)} onCancel={saving.dismiss} />
      )}
      {shows === "saved" && state.now === "saved" && <p className="muted small">Saved as {state.as}, with your colour themes in Settings ▸ Appearance.</p>}
      {shows !== "buttons" && shows !== "saved" && <p className="muted small">{SETTLED[shows]}</p>}
    </div>
  );
}
