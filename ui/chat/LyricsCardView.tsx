import { useState, type FocusEvent } from "react";

import type { Lyrics, LyricsCard } from "../bridge";
import { cardNumbered, isEdited, textOf, withSectionText } from "../model/lyrics";

type Version = "yours" | "claudes";

const VERSION_NAMES: Record<Version, string> = { yours: "Yours", claudes: "Claude's" };

function VersionSwitch({ showing, onShow }: { showing: Version; onShow(version: Version): void }) {
  return (
    <div className="lyrics-switch" role="group" aria-label="Which lyrics">
      {(Object.keys(VERSION_NAMES) as Version[]).map((version) => (
        <button
          key={version}
          type="button"
          aria-pressed={showing === version}
          className={showing === version ? "is-chosen" : undefined}
          onClick={() => onShow(version)}
        >
          {VERSION_NAMES[version]}
        </button>
      ))}
    </div>
  );
}

export function ReadOnlySections({ lyrics }: { lyrics: Lyrics }) {
  return lyrics.sections.map((section, place) => (
    <section key={place} className="lyrics-section">
      <h4>{section.name}</h4>
      {section.lines.map((line, at) => (
        <p key={at}>{line}</p>
      ))}
    </section>
  ));
}

function EditableSections({ lyrics, onEdit }: { lyrics: Lyrics; onEdit(yours: Lyrics): void }) {
  return lyrics.sections.map((section, place) => (
    <section key={place} className="lyrics-section">
      <h4>{section.name}</h4>
      <textarea
        aria-label={section.name}
        rows={Math.max(section.lines.length, 1)}
        value={textOf(section.lines)}
        onChange={(event) => onEdit(withSectionText(lyrics, place, event.target.value))}
      />
    </section>
  ));
}

export interface CardEditing {
  onEdit(card: number, yours: Lyrics): void;
  onKeep(card: number): void;
}

export interface LyricsEditing extends CardEditing {
  putOnNotes(lyrics: Lyrics): Promise<string | null>;
  putWaits: boolean;
}

function PutOnNotes({ lyrics, editing }: { lyrics: Lyrics; editing: LyricsEditing }) {
  const [refused, setRefused] = useState<string | null>(null);
  const put = editing.putOnNotes;
  return (
    <>
      <button type="button" className="lyrics-put" disabled={editing.putWaits} onClick={async () => setRefused(await put(lyrics))}>
        Put on notes
      </button>
      {refused && (
        <p role="status" className="lyrics-refused">
          {refused}
        </p>
      )}
    </>
  );
}

const focusLeaves = (event: FocusEvent<HTMLElement>) => !event.currentTarget.contains(event.relatedTarget);

interface LyricsCardProps {
  card: LyricsCard;
  editing?: LyricsEditing;
}

export function LyricsCardView({ card, editing }: LyricsCardProps) {
  const [chosen, setChosen] = useState<Version>("yours");
  const edited = isEdited(card);
  const showing = edited ? chosen : "yours";
  const onEdit = editing && ((yours: Lyrics) => editing.onEdit(card.id, yours));
  return (
    <div
      role="group"
      aria-label="Lyrics"
      className="lyrics-card"
      onBlur={(event) => {
        if (editing && focusLeaves(event)) editing.onKeep(card.id);
      }}
    >
      <p>
        <strong>{card.yours.title}</strong>
      </p>
      {edited && <VersionSwitch showing={showing} onShow={setChosen} />}
      {showing === "claudes" || !onEdit ? (
        <ReadOnlySections lyrics={card[showing]} />
      ) : (
        <EditableSections lyrics={card.yours} onEdit={onEdit} />
      )}
      {editing && <PutOnNotes lyrics={card[showing]} editing={editing} />}
    </div>
  );
}

interface LyricsCardsProps {
  ids: readonly number[] | undefined;
  lyrics: readonly LyricsCard[];
  editing?: LyricsEditing;
}

export function LyricsCards({ ids, lyrics, editing }: LyricsCardsProps) {
  return ids?.map((id) => {
    const card = cardNumbered(lyrics, id);
    return card && <LyricsCardView key={id} card={card} editing={editing} />;
  });
}
