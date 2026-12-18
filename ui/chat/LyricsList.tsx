import { useState } from "react";

import type { Lyrics, LyricsCard } from "../bridge";
import { cardNumbered, currentVersion, historyOf, newestFirst, sameLyrics, type KeptVersion } from "../model/lyrics";
import { ReadOnlySections } from "./LyricsCardView";
import { StressMarkList, type StressMarkListProps } from "./StressMarkList";

export const whenText = (ms: number): string => new Date(ms).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });

export interface LyricsListActions {
  onMakeCurrent(card: number, lyrics: Lyrics): void;
  onCopy(lyrics: Lyrics): void;
  onClose(): void;
}


function VersionShown({ card, kept, current, actions }: { card: LyricsCard; kept: KeptVersion; current: boolean; actions: LyricsListActions }) {
  return (
    <div role="group" aria-label={`${kept.name} of ${card.yours.title}`} className="lyrics-card">
      <ReadOnlySections lyrics={kept.lyrics} />
      <div className="proposal-actions">
        <button type="button" onClick={() => actions.onCopy(kept.lyrics)}>
          Copy
        </button>
        <button type="button" disabled={current} onClick={() => actions.onMakeCurrent(card.id, kept.lyrics)}>
          Make current
        </button>
      </div>
    </div>
  );
}

function CardHistory({ card, actions, onBack }: { card: LyricsCard; actions: LyricsListActions; onBack(): void }) {
  const history = historyOf(card);
  const [chosen, setChosen] = useState<number | null>(null);
  const shown = history.find((kept) => kept.version === chosen);
  const current = currentVersion(card);
  return (
    <>
      <div className="lyrics-list-head">
        <h3>{card.yours.title}</h3>
        <button type="button" className="quiet" onClick={onBack}>
          Back to the list
        </button>
      </div>
      <ul aria-label="Versions" className="lyrics-list">
        {history.map((kept) => (
          <li key={kept.version}>
            <button type="button" aria-pressed={chosen === kept.version} onClick={() => setChosen(kept.version)}>
              {kept.name}, {whenText(kept.when)}
              {current === kept.version && " (current)"}
            </button>
          </li>
        ))}
      </ul>
      {shown && <VersionShown card={card} kept={shown} current={sameLyrics(shown.lyrics, card.yours)} actions={actions} />}
    </>
  );
}

export function LyricsList({ lyrics, actions, marks }: { lyrics: readonly LyricsCard[]; actions: LyricsListActions; marks: StressMarkListProps }) {
  const [open, setOpen] = useState<number | null>(null);
  const card = open === null ? undefined : cardNumbered(lyrics, open);
  return (
    <section aria-label="Lyrics list" className="chat-messages lyrics-kept">
      {card ? (
        <CardHistory key={card.id} card={card} actions={actions} onBack={() => setOpen(null)} />
      ) : (
        <>
          <div className="lyrics-list-head">
            <h3>Lyrics</h3>
            <button type="button" className="quiet" onClick={actions.onClose}>
              Back to chat
            </button>
          </div>
          {lyrics.length === 0 ? (
            <p className="chat-entry from-notice">No lyrics yet. Lyrics Claude writes for you are kept here.</p>
          ) : (
            <ul aria-label="Every lyrics card" className="lyrics-list">
              {newestFirst(lyrics).map((each) => (
                <li key={each.id}>
                  <button type="button" onClick={() => setOpen(each.id)}>
                    {each.yours.title}, made {whenText(each.made)}
                  </button>
                </li>
              ))}
            </ul>
          )}
          <StressMarkList {...marks} />
        </>
      )}
    </section>
  );
}
