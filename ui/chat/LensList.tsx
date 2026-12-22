import type { ProjectLens } from "../bridge";
import { BLEND_ID, LENSES, lensOf, lensTokens, NO_LENS, type Lens } from "../model/lenses";

export interface LensListProps {
  picked: ProjectLens;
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

export function LensList({ picked, onPick, onClose }: LensListProps) {
  const now = lensOf(picked);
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
          </LensChoice>
        ))}
        {now?.id === BLEND_ID && (
          <LensChoice name={`Blend: ${now.name}`} checked onPick={() => onPick(picked)}>
            <p className="lens-cost">
              {tokensWorded(now)} Leans on: {now.leansOn.join(", ")}.
            </p>
            <p className="lens-card" aria-label="What the blend tells Claude">
              {now.card}
            </p>
          </LensChoice>
        )}
      </ul>
    </section>
  );
}
