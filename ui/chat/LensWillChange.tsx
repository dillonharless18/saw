import { useState } from "react";

import type { ProjectLens } from "../bridge";
import { lensPreview, plainLineOf, type LensPreview } from "../model/lensPreview";
import { kindName, lensTokens, type Lens } from "../model/lenses";
import type { ProjectNow } from "../model/tools";

const tokensWorded = (lens: Lens) =>
  `About ${lensTokens(lens).toLocaleString("en-US")} tokens, sent once when the lens is picked and then kept in the conversation.`;

export function LensCost({ lens }: { lens: Lens }) {
  return (
    <p className="lens-cost">
      {tokensWorded(lens)} Leans on: {lens.leansOn.join(", ")}.
    </p>
  );
}

export function PartLines({ lens }: { lens: Lens }) {
  return (
    <ul aria-label={`What ${lens.name} will change`} className="lens-will-change">
      {lens.parts.map((part) => (
        <li key={part.kind}>
          <strong>{kindName(part.kind)}:</strong> {plainLineOf(part)}
        </li>
      ))}
    </ul>
  );
}

function PreviewLines({ preview }: { preview: LensPreview }) {
  return (
    <ul className="lens-will-change">
      {preview.voiceLeading.map((line) => (
        <li key={line}>{line}</li>
      ))}
      <li>{preview.schemata}</li>
      {preview.tempoAndFeel.map((line) => (
        <li key={line}>{line}</li>
      ))}
    </ul>
  );
}

export type AskClaudeAboutLens = (lens: ProjectLens, name: string) => void;

export interface SongPreviewProps {
  name: string;
  lens: ProjectLens;
  projectNow: ProjectNow;
  onAskClaude: AskClaudeAboutLens;
}

export function SongPreview({ name, lens, projectNow, onAskClaude }: SongPreviewProps) {
  const [preview, setPreview] = useState<LensPreview | null>(null);
  const toggle = () => {
    const project = projectNow();
    setPreview(preview === null && project !== null ? lensPreview(project, lens) : null);
  };
  return (
    <div className="lens-preview" aria-label={`What ${name} will change in this song`} role="group">
      <button type="button" className="quiet" aria-expanded={preview !== null} onClick={toggle}>
        What it will change in this song
      </button>
      {preview && <PreviewLines preview={preview} />}
      <button type="button" className="quiet" onClick={() => onAskClaude(lens, name)}>
        Ask Claude what it would change
      </button>
    </div>
  );
}
