import { useEffect, useRef, useState, type FocusEvent } from "react";

import type { Lyrics, LyricsCard, LyricsSection } from "../bridge";
import {
  cardNumbered,
  isEdited,
  textOf,
  withPaste,
  withSectionAdded,
  withSectionMoved,
  withSectionName,
  withSectionRemoved,
  withSectionText,
  withTitle,
  type Move,
} from "../model/lyrics";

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

type Control = "name" | "up" | "down" | "remove" | "add";

interface Focus {
  place: number;
  control: Control;
}

const OTHER_MOVE: Partial<Record<Control, Control>> = { up: "down", down: "up" };

function focusOn(card: HTMLElement | null, { place, control }: Focus) {
  const find = (wanted: Control) => card?.querySelector<HTMLElement>(`[data-control="${wanted}"][data-place="${place}"]`) ?? null;
  const found = find(control);
  const other = OTHER_MOVE[control];
  const target = found && found.matches(":disabled") && other ? find(other) : found;
  (target ?? card?.querySelector<HTMLElement>('[data-control="add"]'))?.focus();
}

const sectionLabel = (section: LyricsSection, place: number): string => section.name.trim() || `Section ${place + 1}`;

interface SectionEditing {
  lyrics: Lyrics;
  onEdit(yours: Lyrics): void;
  onRemove(yours: Lyrics): void;
  onFocus(focus: Focus): void;
}

function SectionMoves({ place, label, count, editing }: { place: number; label: string; count: number; editing: SectionEditing }) {
  const move = (by: Move, control: Control) => {
    editing.onEdit(withSectionMoved(editing.lyrics, place, by));
    editing.onFocus({ place: place + by, control });
  };
  const remove = () => {
    editing.onRemove(withSectionRemoved(editing.lyrics, place));
    editing.onFocus(place < count - 1 ? { place, control: "name" } : { place: place - 1, control: "add" });
  };
  return (
    <div className="lyrics-section-moves">
      <button type="button" data-control="up" data-place={place} aria-label={`Move Up, ${label}`} disabled={place === 0} onClick={() => move(-1, "up")}>
        Move Up
      </button>
      <button type="button" data-control="down" data-place={place} aria-label={`Move Down, ${label}`} disabled={place === count - 1} onClick={() => move(1, "down")}>
        Move Down
      </button>
      <button type="button" data-control="remove" data-place={place} aria-label={`Remove, ${label}`} onClick={remove}>
        Remove
      </button>
    </div>
  );
}

function EditableSections({ editing }: { editing: SectionEditing }) {
  const { lyrics, onEdit } = editing;
  return lyrics.sections.map((section, place) => {
    const label = sectionLabel(section, place);
    return (
      <section key={place} className="lyrics-section" aria-label={label}>
        <div className="lyrics-section-head">
          <input
            data-control="name"
            data-place={place}
            aria-label={`Section ${place + 1} Name`}
            value={section.name}
            onChange={(event) => onEdit(withSectionName(lyrics, place, event.target.value))}
          />
          <SectionMoves place={place} label={label} count={lyrics.sections.length} editing={editing} />
        </div>
        <textarea
          aria-label={label}
          rows={Math.max(section.lines.length, 1)}
          value={textOf(section.lines)}
          onChange={(event) => onEdit(withSectionText(lyrics, place, event.target.value))}
          onPaste={(event) => {
            const box = event.currentTarget;
            const pasted = withPaste(lyrics, place, box.selectionStart, box.selectionEnd, event.clipboardData.getData("text/plain"));
            if (!pasted) return;
            event.preventDefault();
            onEdit(pasted);
          }}
        />
      </section>
    );
  });
}

function EditableCard({ lyrics, onEdit, onRemove, focusTitle }: { lyrics: Lyrics; onEdit(yours: Lyrics): void; onRemove(yours: Lyrics): void; focusTitle: boolean }) {
  const card = useRef<HTMLDivElement>(null);
  const [focus, setFocus] = useState<Focus | null>(null);
  useEffect(() => {
    if (!focus) return;
    focusOn(card.current, focus);
    setFocus(null);
  }, [focus]);
  const add = () => {
    onEdit(withSectionAdded(lyrics));
    setFocus({ place: lyrics.sections.length, control: "name" });
  };
  return (
    <div ref={card} className="lyrics-editing">
      <input className="lyrics-title" aria-label="Title" autoFocus={focusTitle} value={lyrics.title} onChange={(event) => onEdit(withTitle(lyrics, event.target.value))} />
      <EditableSections editing={{ lyrics, onEdit, onRemove, onFocus: setFocus }} />
      <button type="button" className="lyrics-add" data-control="add" onClick={add}>
        Add Section
      </button>
    </div>
  );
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
  focusTitle?: boolean;
}

export function LyricsCardView({ card, editing, focusTitle = false }: LyricsCardProps) {
  const [chosen, setChosen] = useState<Version>("yours");
  const claudes = isEdited(card) ? card.claudes : undefined;
  const showing = claudes && chosen === "claudes" ? claudes : card.yours;
  const editable = editing && showing === card.yours;
  return (
    <div
      role="group"
      aria-label="Lyrics"
      className="lyrics-card"
      onBlur={(event) => {
        if (editing && focusLeaves(event)) editing.onKeep(card.id);
      }}
    >
      {!editable && (
        <p>
          <strong>{showing.title}</strong>
        </p>
      )}
      {claudes && <VersionSwitch showing={chosen} onShow={setChosen} />}
      {editable ? (
        <EditableCard
          lyrics={card.yours}
          focusTitle={focusTitle}
          onEdit={(yours) => editing.onEdit(card.id, yours)}
          onRemove={(yours) => {
            editing.onKeep(card.id);
            editing.onEdit(card.id, yours);
          }}
        />
      ) : (
        <ReadOnlySections lyrics={showing} />
      )}
      {editing && <PutOnNotes lyrics={showing} editing={editing} />}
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
