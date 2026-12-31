import { useState } from "react";

import { AskingFirst } from "../AskingFirst";
import { useKeysBackToOpener, type Dismiss } from "../givingKeysBack";
import { deleted, renamed, type ColourThemesChangeOf } from "../themes/yours";
import { ColourThemeNameForm } from "./ColourThemeNameForm";

interface Asking {
  about: string;
  what: "rename" | "delete";
}

function AskingToDelete({ name, onDelete, onKeepIt }: { name: string; onDelete(): void; onKeepIt: Dismiss }) {
  return (
    <AskingFirst
      label={`Delete ${name}?`}
      question={`Delete ${name}? It cannot be brought back, and SAW goes back to its own colours.`}
      shape={{ above: false, className: "settings-hint" }}
      className="colour-theme-actions"
      act="Delete"
      onAct={onDelete}
      keep="Keep it"
      onKeep={onKeepIt}
    />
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
