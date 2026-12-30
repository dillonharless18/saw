import type { LyricsCard } from "../bridge";
import { cardNumbered } from "../model/lyrics";
import { offerStanding, type LineOffer, type LineVerdict, type OfferStanding } from "../model/lineOffers";

export type UseLine = (offer: LineOffer, words: string) => void;

const VERDICT_HEADS: Record<LineVerdict["kind"], string> = {
  fits: "Fits",
  fallsWrong: "Stress falls wrong",
  doesNotFit: "Doesn't fit the notes",
  notChecked: "Not checked",
};

const lineNamed = ({ section, line, sectionName }: LineOffer) => `${sectionName.trim() || `Section ${section + 1}`}, line ${line + 1}`;

function OfferedLineView({ words, verdict, standing, onUse }: { words: string; verdict: LineVerdict; standing: OfferStanding; onUse: (() => void) | null }) {
  const inCard = standing.kind === "inCard" && standing.words === words;
  return (
    <li className="line-offer" data-verdict={verdict.kind}>
      <p className="line-offer-words">{words}</p>
      <p className="line-offer-verdict">
        <strong>{VERDICT_HEADS[verdict.kind]}</strong>: {verdict.told}
      </p>
      {inCard ? (
        <p className="line-offer-used">In the card</p>
      ) : (
        onUse &&
        standing.kind !== "changed" && (
          <button type="button" className="lyrics-put" aria-label={`Use This Line: ${words}`} onClick={onUse}>
            Use This Line
          </button>
        )
      )}
    </li>
  );
}

function LineOfferView({ offer, card, onUse }: { offer: LineOffer; card: LyricsCard | undefined; onUse: UseLine | null }) {
  const standing = offerStanding(card, offer);
  const title = `Other lines for ${lineNamed(offer)}`;
  return (
    <div role="group" aria-label={title} className="lyrics-card line-offers">
      <p>
        <strong>{title}</strong>
      </p>
      <p className="line-offer-was">
        {standing.kind === "open" ? "Line now" : "Was"}: {offer.was}
      </p>
      <ul>
        {offer.offered.map(({ words, verdict }) => (
          <OfferedLineView key={words} words={words} verdict={verdict} standing={standing} onUse={onUse && (() => onUse(offer, words))} />
        ))}
      </ul>
      {standing.kind === "changed" && <p className="lyrics-refused">The line has changed in the card since, so these can't be used.</p>}
    </div>
  );
}

export function LineOffersCards({ offers, lyrics, onUse }: { offers: readonly LineOffer[] | undefined; lyrics: readonly LyricsCard[]; onUse: UseLine | null }) {
  return offers?.map((offer, place) => <LineOfferView key={place} offer={offer} card={cardNumbered(lyrics, offer.card)} onUse={onUse} />);
}
