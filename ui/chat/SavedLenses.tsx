import { useCallback, useEffect, useId, useState, type ReactNode } from "react";

import type { Bridge, LensBlend, ProjectLens, SavedLensesRead } from "../bridge";
import { messageOf } from "../errors";
import { dismissingOnClick, useKeysBackToOpener, type Dismiss } from "../givingKeysBack";
import { lensOf } from "../model/lenses";
import { droppedParts, droppedWorded, isInUse, renamed, savedCopy, unreadable, withoutSaved, withSaved } from "../model/savedLenses";
import type { Checked } from "../model/toolRequests";
import { picksFromProject, type BlendPicks } from "../model/blendGrid";
import type { LensFound } from "../model/lensSearch";
import { ClaudeReads, LensLine, StartBlend } from "./LensLine";
import { PartLines } from "./LensWillChange";

export type SavedLensesBridge = Pick<Bridge, "savedLenses" | "keepSavedLenses" | "startNewSavedLenses">;

export interface SavedLenses {
  read: SavedLensesRead;
  said: string | null;
  save(lens: LensBlend): Promise<boolean>;
  rename(from: string, to: string): Promise<boolean>;
  remove(name: string): Promise<boolean>;
  startNew(): Promise<void>;
}

const NOTHING_READ: SavedLensesRead = { lenses: [], trouble: null };

export function useSavedLenses(bridge: SavedLensesBridge): SavedLenses {
  const [read, setRead] = useState<SavedLensesRead>(NOTHING_READ);
  const [said, setSaid] = useState<string | null>(null);

  const reread = useCallback(
    () =>
      bridge.savedLenses().then(setRead, (error: unknown) => setRead(unreadable(error))),
    [bridge],
  );

  useEffect(() => void reread(), [reread]);

  const kept = async (change: (saved: LensBlend[]) => Checked<LensBlend[]>, done: string): Promise<boolean> => {
    const now = await bridge.savedLenses().catch(unreadable);
    const checked = now.trouble === null ? change(now.lenses) : { refusal: now.trouble.said };
    if ("refusal" in checked) {
      setSaid(checked.refusal);
      return false;
    }
    try {
      await bridge.keepSavedLenses(checked.request);
      setSaid(done);
      return true;
    } catch (error) {
      setSaid(messageOf(error));
      return false;
    } finally {
      await reread();
    }
  };

  return {
    read,
    said,
    save: (lens) => kept((saved) => withSaved(saved, lens), `Saved "${lens.name.trim()}". It is in every project's Lens menu.`),
    rename: (from, to) => kept((saved) => renamed(saved, from, to), `Renamed "${from}" to "${to.trim()}". Projects using it keep their copy under its old name.`),
    remove: (name) => kept((saved) => withoutSaved(saved, name), `Deleted "${name}". Projects using it keep their copy.`),
    async startNew() {
      try {
        await bridge.startNewSavedLenses();
        setSaid("A new list of saved lenses is started. The damaged one is kept beside it under a new name.");
      } catch (error) {
        setSaid(messageOf(error));
      }
      await reread();
    },
  };
}

function NameForm({ label, start, submit, onName, onCancel }: { label: string; start: string; submit: string; onName(name: string): void; onCancel(): void }) {
  const [name, setName] = useState(start);
  return (
    <form
      className="lens-name-form"
      onSubmit={(event) => {
        event.preventDefault();
        onName(name);
      }}
    >
      <input aria-label={label} value={name} onChange={(event) => setName(event.target.value)} autoFocus />
      <button type="submit">{submit}</button>
      <button type="button" className="quiet" onClick={onCancel}>
        Cancel
      </button>
    </form>
  );
}

export function SaveAs({ blend, onSave }: { blend: LensBlend | null; onSave(lens: LensBlend): Promise<boolean> }) {
  const [naming, setNaming] = useState(false);
  if (!naming || blend === null) {
    return (
      <button type="button" disabled={blend === null} onClick={() => setNaming(true)}>
        Save as…
      </button>
    );
  }
  return (
    <NameForm
      label="Name for this blend"
      start=""
      submit="Save"
      onName={(name) => void onSave({ name, parts: blend.parts }).then((saved) => saved && setNaming(false))}
      onCancel={() => setNaming(false)}
    />
  );
}

type Asking = "nothing" | "rename" | "delete";

function AskingToDelete({ name, onDelete, onKeep }: { name: string; onDelete(): void; onKeep: Dismiss }) {
  const warning = useId();
  return (
    <div className="lens-actions" role="group" aria-label={`Delete ${name}?`} aria-describedby={warning}>
      <span id={warning} className="lens-cost">Delete {name}? Projects using it keep their copy.</span>
      <button type="button" onClick={onDelete}>
        Delete
      </button>
      <button type="button" className="quiet" autoFocus aria-describedby={warning} onClick={dismissingOnClick(onKeep)}>
        Keep it
      </button>
    </div>
  );
}

function SavedLensActions({ lens, saved }: { lens: LensBlend; saved: SavedLenses }) {
  const [asking, setAsking] = useState<Asking>("nothing");
  const deleteQuestion = useKeysBackToOpener(() => setAsking("nothing"));
  if (asking === "rename") {
    return (
      <NameForm
        label={`New name for ${lens.name}`}
        start={lens.name}
        submit="Rename"
        onName={(to) => void saved.rename(lens.name, to).then((done) => done && setAsking("nothing"))}
        onCancel={() => setAsking("nothing")}
      />
    );
  }
  if (asking === "delete") return <AskingToDelete name={lens.name} onDelete={() => void saved.remove(lens.name)} onKeep={deleteQuestion.dismiss} />;
  return (
    <div className="lens-actions">
      <button type="button" className="quiet" aria-label={`Rename ${lens.name}`} onClick={() => setAsking("rename")}>
        Rename
      </button>
      <button ref={deleteQuestion.opener} type="button" className="quiet" aria-label={`Delete ${lens.name}`} onClick={() => setAsking("delete")}>
        Delete
      </button>
    </div>
  );
}

export interface SavedLensChoiceProps {
  lens: LensBlend;
  picked: ProjectLens;
  saved: SavedLenses;
  opened: boolean;
  found: LensFound;
  onPick(lens: ProjectLens): void;
  onOpen(): void;
  onStart(picks: BlendPicks): void;
  children: ReactNode;
}

function DroppedNote({ lens, usable }: { lens: LensBlend; usable: boolean }) {
  const dropped = droppedParts(lens);
  if (dropped.length === 0) return null;
  return <p className="lens-cost">{usable ? droppedWorded(dropped) : `None of its parts exist now: ${droppedWorded(dropped)}`}</p>;
}

export function SavedLensChoice({ lens, picked, saved, opened, found, onPick, onOpen, onStart, children }: SavedLensChoiceProps) {
  const copy = savedCopy(lens);
  const read = copy === null ? null : lensOf(copy);
  return (
    <LensLine
      name={lens.name}
      checked={isInUse(picked, lens)}
      disabled={copy === null}
      opened={opened}
      found={found}
      note={<DroppedNote lens={lens} usable={copy !== null} />}
      onPick={() => copy && onPick(copy)}
      onOpen={onOpen}
    >
      {read && (
        <>
          <PartLines lens={read} />
          {children}
          <StartBlend name={lens.name} onStart={() => onStart(picksFromProject(copy))} />
          <ClaudeReads lens={read} label={`What your ${lens.name} lens tells Claude`} />
        </>
      )}
      <SavedLensActions lens={lens} saved={saved} />
    </LensLine>
  );
}

export function SavedLensesTroubleNote({ saved }: { saved: SavedLenses }) {
  const { trouble } = saved.read;
  if (trouble === null) return null;
  return (
    <div className="lens-trouble" role="alert">
      <p className="lens-cost">{trouble.said}</p>
      {trouble.cause === "damaged" && (
        <button type="button" onClick={() => void saved.startNew()}>
          Start a new list
        </button>
      )}
    </div>
  );
}
