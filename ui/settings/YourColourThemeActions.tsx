import { useId, useState } from "react";

import { dismissingOnClick, useKeysBackToOpener, type Dismiss } from "../givingKeysBack";
import { deleted, renamed, type ColourThemesChangeOf } from "../themes/yours";
import { ColourThemeNameForm } from "./ColourThemeNameForm";

interface Asking {
  about: string;
  what: "rename" | "delete";
}

function AskingToDelete({ name, onDelete, onKeepIt }: { name: string; onDelete(): void; onKeepIt: Dismiss }) {
  const warning = useId();
  return (
    <div className="colour-theme-actions" role="group" aria-label={`Delete ${name}?`} aria-describedby={warning}>
      <span id={warning} className="settings-hint">
        Delete {name}? It cannot be brought back, and SAW goes back to its own colours.
      </span>
      <button type="button" onClick={onDelete}>
        Delete
      </button>
      <button type="button" autoFocus aria-describedby={warning} onClick={dismissingOnClick(onKeepIt)}>
        Keep it
      </button>
    </div>
  );
}

export interface YourColourThemeActionsProps {
  name: string;
  onChange(change: ColourThemesChangeOf): Promise<boolean>;
}

export function YourColourThemeActions({ name, onChange }: YourColourThemeActionsProps) {
  const [asking, setAsking] = useState<Asking | null>(null);
  const askingNow = asking !== null && asking.about === name ? asking.what : null;
  const nothingAsked = () => setAsking(null);
  const renameForm = useKeysBackToOpener(nothingAsked);
  const deleteQuestion = useKeysBackToOpener(nothingAsked);
  if (askingNow === "rename") {
    return (
      <ColourThemeNameForm
        label={`New name for ${name}`}
        start={name}
        submit="Rename"
        onName={(to) => void onChange((yours) => renamed(yours, name, to, name)).then((done) => done && renameForm.dismiss("keyboard"))}
        onCancel={renameForm.dismiss}
      />
    );
  }
  if (askingNow === "delete") return <AskingToDelete name={name} onDelete={() => void onChange((yours) => deleted(yours, name, name))} onKeepIt={deleteQuestion.dismiss} />;
  return (
    <>
      <button ref={renameForm.opener} type="button" aria-label={`Rename ${name}`} onClick={() => setAsking({ about: name, what: "rename" })}>
        Rename…
      </button>
      <button ref={deleteQuestion.opener} type="button" aria-label={`Delete ${name}`} onClick={() => setAsking({ about: name, what: "delete" })}>
        Delete…
      </button>
    </>
  );
}
