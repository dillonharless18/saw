import type { MemoryCard, MemoryCards } from "./memoryCards";
import { isAnswerable } from "./memoryCards";

export interface MemoryAnswers {
  onAccept(id: number): void;
  onReject(id: number): void;
}

const SETTLED: Record<"keeping" | "kept" | "rejected", string> = {
  keeping: "Remembering…",
  kept: "Remembered. Settings → Claude lists what Claude remembers.",
  rejected: "Not remembered.",
};

export function MemoryCardsView({ ids, cards, answers }: { ids: readonly number[] | undefined; cards: MemoryCards; answers: MemoryAnswers }) {
  return ids?.map((id) => {
    const card = cards.get(id);
    return card && <MemoryCardView key={id} card={card} onAccept={() => answers.onAccept(id)} onReject={() => answers.onReject(id)} />;
  });
}

function MemoryCardView({ card, onAccept, onReject }: { card: MemoryCard; onAccept(): void; onReject(): void }) {
  const { state } = card;
  return (
    <div role="group" aria-label="Remember this?" className="question-card">
      <p className="muted small">Remember this?</p>
      <p>{card.fact}</p>
      {state.now === "refused" && (
        <p role="alert" className="small">
          {state.why}
        </p>
      )}
      {isAnswerable(state) ? (
        <div className="proposal-actions">
          <button type="button" className="primary" onClick={onAccept}>
            Accept
          </button>
          <button type="button" onClick={onReject}>
            Reject
          </button>
        </div>
      ) : (
        <p className="muted small">{SETTLED[state.now]}</p>
      )}
    </div>
  );
}
