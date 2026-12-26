import { useState, type KeyboardEvent } from "react";

import type { LensBlend, ProjectLens } from "../bridge";
import { picksFromLens, picksFromProject, type BlendPicks } from "../model/blendGrid";
import { BLEND_ID, LENSES, lensNamed, lensOf, NO_LENS, type Lens } from "../model/lenses";
import { lensFound, wordsSought, type LensFound } from "../model/lensSearch";
import { isInUse, savedCopy } from "../model/savedLenses";
import type { ProjectNow } from "../model/tools";
import { BlendGrid } from "./BlendGrid";
import { ClaudeReads, LensLine, StartBlend } from "./LensLine";
import { PartLines, SongPreview, type AskClaudeAboutLens } from "./LensWillChange";
import { SavedLensChoice, SavedLensesTroubleNote, useSavedLenses, type SavedLenses, type SavedLensesBridge } from "./SavedLenses";

export interface LensListProps {
  bridge: SavedLensesBridge;
  picked: ProjectLens;
  projectNow: ProjectNow;
  onAskClaude: AskClaudeAboutLens;
  onPick(lens: ProjectLens): void;
  onClose(): void;
}

interface Found<Item> {
  item: Item;
  found: LensFound;
}

const foundAmong = <Item,>(items: readonly Item[], found: (item: Item) => LensFound | null): Found<Item>[] =>
  items.flatMap((item) => {
    const each = found(item);
    return each === null ? [] : [{ item, found: each }];
  });

const savedSought = (lens: LensBlend) => {
  const copy = savedCopy(lens);
  const read = copy === null ? null : lensOf(copy);
  return read ?? { name: lens.name, parts: [] };
};

const savedKey = (name: string): string => `saved ${name}`;

interface Opening {
  opened: string | null;
  open(key: string): void;
  moved(from: string, to: string): void;
}

interface LensesShown {
  opening: Opening;
  picked: ProjectLens;
  projectNow: ProjectNow;
  onAskClaude: AskClaudeAboutLens;
  onPick(lens: ProjectLens): void;
  onStart(picks: BlendPicks): void;
}

function BuiltInLenses({ shown, lenses }: { shown: LensesShown; lenses: readonly Found<Lens>[] }) {
  const now = lensOf(shown.picked);
  return (
    <>
      <h4 className="lens-group">Built in ({lenses.length})</h4>
      <ul aria-label="Built in" className="lens-list">
        {lenses.map(({ item: lens, found }) => (
          <LensLine
            key={lens.id}
            name={lens.name}
            checked={now?.id === lens.id}
            opened={shown.opening.opened === `built-in ${lens.id}`}
            found={found}
            onPick={() => shown.onPick(lens.id)}
            onOpen={() => shown.opening.open(`built-in ${lens.id}`)}
          >
            <PartLines lens={lens} />
            <SongPreview name={lens.name} lens={lens.id} projectNow={shown.projectNow} onAskClaude={shown.onAskClaude} />
            <StartBlend name={lens.name} onStart={() => shown.onStart(picksFromLens(lens))} />
            <ClaudeReads lens={lens} label={`What the ${lens.name} lens tells Claude`} />
          </LensLine>
        ))}
      </ul>
    </>
  );
}

function BlendInUse({ shown, blend }: { shown: LensesShown; blend: Found<Lens> }) {
  const { item: lens, found } = blend;
  const name = `Blend: ${lens.name}`;
  return (
    <ul aria-label="The blend in use" className="lens-list">
      <LensLine name={name} checked opened={shown.opening.opened === "blend"} found={found} onPick={() => shown.onPick(shown.picked)} onOpen={() => shown.opening.open("blend")}>
        <PartLines lens={lens} />
        <SongPreview name="the blend" lens={shown.picked} projectNow={shown.projectNow} onAskClaude={shown.onAskClaude} />
        <StartBlend name={name} onStart={() => shown.onStart(picksFromProject(shown.picked))} />
        <ClaudeReads lens={lens} label="What the blend tells Claude" />
      </LensLine>
    </ul>
  );
}

function YourLenses({ shown, saved, lenses }: { shown: LensesShown; saved: SavedLenses; lenses: readonly Found<LensBlend>[] }) {
  const noneSaved = saved.read.lenses.length === 0 && saved.read.trouble === null;
  return (
    <>
      <h4 className="lens-group">Your lenses ({lenses.length})</h4>
      <SavedLensesTroubleNote saved={saved} />
      {saved.said !== null && (
        <p className="lens-cost" role="status">
          {saved.said}
        </p>
      )}
      {noneSaved ? (
        <p className="lens-cost">None saved yet. Build one with Blend… and Save as… to keep it for every project.</p>
      ) : (
        <ul aria-label="Your lenses" className="lens-list">
          {lenses.map(({ item: lens, found }) => (
            <SavedLensChoice
              key={lens.name}
              lens={lens}
              picked={shown.picked}
              saved={saved}
              opened={shown.opening.opened === savedKey(lens.name)}
              found={found}
              onPick={shown.onPick}
              onOpen={() => shown.opening.open(savedKey(lens.name))}
              onStart={shown.onStart}
            >
              <SongPreview name={lens.name} lens={lens} projectNow={shown.projectNow} onAskClaude={shown.onAskClaude} />
            </SavedLensChoice>
          ))}
        </ul>
      )}
    </>
  );
}

function LensSearch({ typed, onType }: { typed: string; onType(typed: string): void }) {
  const clearFirst = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key !== "Escape" || typed === "") return;
    event.preventDefault();
    event.stopPropagation();
    onType("");
  };
  return (
    <input
      type="search"
      className="lens-search"
      aria-label="Find a lens"
      placeholder="Find a lens, or a word like swing"
      value={typed}
      onChange={(event) => onType(event.target.value)}
      onKeyDown={clearFirst}
    />
  );
}

function InUse({ picked, onPick }: { picked: ProjectLens; onPick(lens: ProjectLens): void }) {
  return (
    <div className="lens-in-use">
      <span>
        In use: <strong>{lensNamed(picked)}</strong>
      </span>
      {picked !== NO_LENS && (
        <button type="button" className="quiet" onClick={() => onPick(NO_LENS)}>
          Use no lens
        </button>
      )}
    </div>
  );
}

function useOpening(): Opening {
  const [opened, setOpened] = useState<string | null>(null);
  return {
    opened,
    open: (key) => setOpened((now) => (now === key ? null : key)),
    moved: (from, to) => setOpened((now) => (now === from ? to : now)),
  };
}

export function LensList({ bridge, picked, projectNow, onAskClaude, onPick, onClose }: LensListProps) {
  const now = lensOf(picked);
  const opening = useOpening();
  const savedNow = useSavedLenses(bridge);
  const saved: SavedLenses = {
    ...savedNow,
    rename: (from, to) =>
      savedNow.rename(from, to).then((done) => {
        if (done) opening.moved(savedKey(from), savedKey(to.trim()));
        return done;
      }),
  };
  const [typed, setTyped] = useState("");
  const [picks, setPicks] = useState<BlendPicks | null>(null);
  const [blendStarts, setBlendStarts] = useState(0);
  const onStart = (from: BlendPicks) => {
    setPicks(from);
    setBlendStarts((starts) => starts + 1);
  };
  const sought = wordsSought(typed);
  const builtIn = foundAmong(LENSES, (lens) => lensFound(lens, sought));
  const yours = foundAmong(saved.read.lenses, (lens) => lensFound(savedSought(lens), sought));
  const unsavedBlend = now?.id === BLEND_ID && !saved.read.lenses.some((lens) => isInUse(picked, lens)) ? foundAmong([now], (lens) => lensFound(lens, sought)) : [];
  const anySaved = saved.read.lenses.length > 0 || saved.read.trouble !== null;
  const showsYours = sought === null || yours.length > 0 || saved.read.trouble !== null;
  const shown: LensesShown = { opening, picked, projectNow, onAskClaude, onPick, onStart };
  const yourLenses = showsYours && <YourLenses shown={shown} saved={saved} lenses={yours} />;
  return (
    <section aria-label="Lenses" className="chat-messages lenses">
      <div className="lyrics-list-head">
        <h3>Lens</h3>
        <button type="button" className="quiet" onClick={onClose}>
          Back to chat
        </button>
      </div>
      <InUse picked={picked} onPick={onPick} />
      <p className="lens-note">A lens tells Claude how a genre works. Picking one changes no notes.</p>
      <LensSearch typed={typed} onType={setTyped} />
      {picks === null ? (
        <button type="button" className="lens-blend" onClick={() => setPicks(picksFromProject(picked))}>
          Blend…
        </button>
      ) : (
        <>
          <button type="button" className="quiet lens-blend" onClick={() => setPicks(null)}>
            Close the blend
          </button>
          <BlendGrid key={blendStarts} picks={picks} projectNow={projectNow} onAskClaude={onAskClaude} onPicks={setPicks} onUse={onPick} onSave={saved.save} />
        </>
      )}
      {sought !== null && builtIn.length + yours.length + unsavedBlend.length === 0 && (
        <p className="lens-cost" role="status">
          No lens has “{typed.trim()}”.
        </p>
      )}
      {unsavedBlend.map((blend) => (
        <BlendInUse key="blend" shown={shown} blend={blend} />
      ))}
      {anySaved && yourLenses}
      {builtIn.length > 0 && <BuiltInLenses shown={shown} lenses={builtIn} />}
      {!anySaved && yourLenses}
    </section>
  );
}
