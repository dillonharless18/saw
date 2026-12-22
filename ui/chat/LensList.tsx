import { useState } from "react";

import type { ProjectLens } from "../bridge";
import { picksFromLens, picksFromProject, type BlendPicks } from "../model/blendGrid";
import { BLEND_ID, kindName, LENSES, lensOf, lensTokens, NO_LENS, type Lens } from "../model/lenses";
import { isInUse } from "../model/savedLenses";
import { plainLineOf } from "../model/lensPreview";
import type { ProjectNow } from "../model/tools";
import { BlendGrid } from "./BlendGrid";
import { PartLines, SongPreview, type AskClaudeAboutLens } from "./LensWillChange";
import { SavedLensChoice, SavedLensesTroubleNote, useSavedLenses, type SavedLensesBridge } from "./SavedLenses";

export interface LensListProps {
  bridge: SavedLensesBridge;
  picked: ProjectLens;
  projectNow: ProjectNow;
  onAskClaude: AskClaudeAboutLens;
  onPick(lens: ProjectLens): void;
  onClose(): void;
}

const tokensWorded = (lens: Lens) =>
  `About ${lensTokens(lens).toLocaleString("en-US")} tokens, sent once when the lens is picked and then kept in the conversation.`;

function LensChoice({ name, checked, onPick, children }: { name: string; checked: boolean; onPick(): void; children: React.ReactNode }) {
  return (
    <li>
      <label>
        <input type="radio" name="lens" checked={checked} onChange={onPick} /> {name}
      </label>
      {children}
    </li>
  );
}

function LensParts({ lens, onStart }: { lens: Lens; onStart(): void }) {
  return (
    <details className="lens-parts">
      <summary>{lens.parts.length} parts</summary>
      <ul aria-label={`The ${lens.name} lens's parts`}>
        {lens.parts.map((part) => (
          <li key={part.kind}>
            <strong>{kindName(part.kind)}:</strong> {plainLineOf(part)}
            <p className="lens-card" aria-label={`${kindName(part.kind)}, as Claude reads it`}>
              {part.text}
            </p>
          </li>
        ))}
      </ul>
      <button type="button" aria-label={`Start a blend from ${lens.name}`} onClick={onStart}>
        Start a blend from this
      </button>
    </details>
  );
}

export function LensList({ bridge, picked, projectNow, onAskClaude, onPick, onClose }: LensListProps) {
  const now = lensOf(picked);
  const saved = useSavedLenses(bridge);
  const savedInUse = saved.read.lenses.some((lens) => isInUse(picked, lens));
  const [picks, setPicks] = useState<BlendPicks | null>(null);
  const [blendStarts, setBlendStarts] = useState(0);
  const startFrom = (lens: Lens) => {
    setPicks(picksFromLens(lens));
    setBlendStarts((starts) => starts + 1);
  };
  return (
    <section aria-label="Lenses" className="chat-messages lenses">
      <div className="lyrics-list-head">
        <h3>Lens</h3>
        <button type="button" className="quiet" onClick={onClose}>
          Back to chat
        </button>
      </div>
      <p className="lens-note">
        A lens is a genre's way of working, kept with this project. When one is picked, Claude reads its card, below, with your
        next message and follows it where it applies. Claude may pick one when the genre comes up, and says so when it does.
      </p>
      <p className="lens-note">
        Picking a lens changes no notes: it changes what Claude suggests and which checks apply. Open What it will change in this song to
        see, before you pick, what SAW can work out from your song.
      </p>
      <ul aria-label="Every lens" className="lens-list">
        <LensChoice name="No lens" checked={now === NO_LENS} onPick={() => onPick(null)}>
          <p className="lens-cost">Claude reads no card.</p>
        </LensChoice>
        {LENSES.map((lens) => (
          <LensChoice key={lens.id} name={lens.name} checked={now?.id === lens.id} onPick={() => onPick(lens.id)}>
            <p className="lens-cost">
              {tokensWorded(lens)} Leans on: {lens.leansOn.join(", ")}.
            </p>
            <p className="lens-card" aria-label={`What the ${lens.name} lens tells Claude`}>
              {lens.card}
            </p>
            <LensParts lens={lens} onStart={() => startFrom(lens)} />
            <SongPreview name={lens.name} lens={lens.id} projectNow={projectNow} onAskClaude={onAskClaude} />
          </LensChoice>
        ))}
        {now?.id === BLEND_ID && !savedInUse && (
          <LensChoice name={`Blend: ${now.name}`} checked onPick={() => onPick(picked)}>
            <p className="lens-cost">
              {tokensWorded(now)} Leans on: {now.leansOn.join(", ")}.
            </p>
            <p className="lens-card" aria-label="What the blend tells Claude">
              {now.card}
            </p>
            <PartLines lens={now} />
          </LensChoice>
        )}
      </ul>
      <h4 className="lens-group">Your lenses</h4>
      <SavedLensesTroubleNote saved={saved} />
      {saved.said !== null && (
        <p className="lens-cost" role="status">
          {saved.said}
        </p>
      )}
      {saved.read.lenses.length === 0 && saved.read.trouble === null ? (
        <p className="lens-cost">None saved yet. Build a blend below and Save as… to keep it for every project.</p>
      ) : (
        <ul aria-label="Your lenses" className="lens-list">
          {saved.read.lenses.map((lens) => (
            <SavedLensChoice key={lens.name} lens={lens} picked={picked} saved={saved} onPick={onPick} tokensWorded={tokensWorded}>
              <SongPreview name={lens.name} lens={lens} projectNow={projectNow} onAskClaude={onAskClaude} />
            </SavedLensChoice>
          ))}
        </ul>
      )}
      {picks === null ? (
        <button type="button" onClick={() => setPicks(picksFromProject(picked))}>
          Blend…
        </button>
      ) : (
        <>
          <button type="button" className="quiet" onClick={() => setPicks(null)}>
            Close the blend
          </button>
          <BlendGrid key={blendStarts} picks={picks} projectNow={projectNow} onAskClaude={onAskClaude} onPicks={setPicks} onUse={onPick} onSave={saved.save} />
        </>
      )}
    </section>
  );
}
