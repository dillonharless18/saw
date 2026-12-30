import { useState } from "react";

import type { Lyrics, LyricsCard } from "../bridge";
import { UNTITLED_LYRICS, cardNumbered, currentVersion, historyOf, newestFirst, sameLyrics, type KeptVersion } from "../model/lyrics";
import { LyricsCardView, ReadOnlySections, type LyricsEditing } from "./LyricsCardView";
import { StressMarkList, type StressMarkListProps } from "./StressMarkList";

export const whenText = (ms: number): string => new Date(ms).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });

export interface LyricsListActions {
  onMakeCurrent(card: number, lyrics: Lyrics): void;
  onCopy(lyrics: Lyrics): void;
  onClose(): void;
  onNew(): number;
  onBack(): void;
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

interface CardPage {
  card: LyricsCard;
  actions: LyricsListActions;
  editing: LyricsEditing;
  isNew: boolean;
  onBack(): void;
}

function CardHistory({ card, actions, editing, isNew, onBack }: CardPage) {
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
      <LyricsCardView card={card} editing={editing} focusTitle={isNew} />
      <h4 className="lyrics-versions-head">Versions</h4>
      {history.length === 0 && <p className="chat-entry from-notice">None kept yet. A version is kept when you leave the card.</p>}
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

interface LyricsListProps {
  lyrics: readonly LyricsCard[];
  actions: LyricsListActions;
  editing: LyricsEditing;
  marks: StressMarkListProps;
}

export function LyricsList({ lyrics, actions, editing, marks }: LyricsListProps) {
  const [open, setOpen] = useState<number | null>(null);
  const [justMade, setJustMade] = useState<number | null>(null);
  const backToTheList = () => {
    actions.onBack();
    setOpen(null);
    setJustMade(null);
  };
  const card = open === null ? undefined : cardNumbered(lyrics, open);
  return (
    <section aria-label="Lyrics list" className="chat-messages lyrics-kept">
      {card ? (
        <CardHistory key={card.id} card={card} actions={actions} editing={editing} isNew={justMade === card.id} onBack={backToTheList} />
      ) : (
        <>
          <div className="lyrics-list-head">
            <h3>Lyrics</h3>
            <button
              type="button"
              onClick={() => {
                const id = actions.onNew();
                setJustMade(id);
                setOpen(id);
              }}
            >
              New Lyrics
            </button>
            <button type="button" className="quiet" onClick={actions.onClose}>
              Back to chat
            </button>
          </div>
          {lyrics.length === 0 ? (
            <p className="chat-entry from-notice">No lyrics yet. Start your own with New Lyrics, or ask Claude for some.</p>
          ) : (
            <ul aria-label="Every lyrics card" className="lyrics-list">
              {newestFirst(lyrics).map((each) => (
                <li key={each.id}>
                  <button type="button" onClick={() => setOpen(each.id)}>
                    {each.yours.title.trim() || UNTITLED_LYRICS}, made {whenText(each.made)}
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
