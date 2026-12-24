import { useId, useState } from "react";

import { dismissingOnClick, useKeysBackToOpener, type Dismiss } from "../givingKeysBack";
import { deleted, renamed, type ColourThemesChange, type YourColourTheme } from "../themes/yours";
import { ColourThemeNameForm } from "./ColourThemeNameForm";

type Asking = "nothing" | "rename" | "delete";

function AskingToDelete({ name, onDelete, onKeep }: { name: string; onDelete(): void; onKeep: Dismiss }) {
  const warning = useId();
  return (
    <div className="colour-theme-actions" role="group" aria-label={`Delete ${name}?`} aria-describedby={warning}>
      <span id={warning} className="settings-hint">
        Delete {name}? It cannot be brought back, and SAW goes back to its own colours.
      </span>
      <button type="button" onClick={onDelete}>
        Delete
      </button>
      <button type="button" autoFocus aria-describedby={warning} onClick={dismissingOnClick(onKeep)}>
        Keep it
      </button>
    </div>
  );
}

export interface YourColourThemeActionsProps {
  name: string;
  yours: readonly YourColourTheme[];
  onKeep(change: ColourThemesChange): Promise<boolean>;
}

export function YourColourThemeActions({ name, yours, onKeep }: YourColourThemeActionsProps) {
  const [asking, setAsking] = useState<Asking>("nothing");
  const deleteQuestion = useKeysBackToOpener(() => setAsking("nothing"));
  if (asking === "rename") {
    return (
      <ColourThemeNameForm
        label={`New name for ${name}`}
        start={name}
        submit="Rename"
        onName={(to) => void onKeep(renamed(yours, name, to, name)).then((done) => done && setAsking("nothing"))}
        onCancel={() => setAsking("nothing")}
      />
    );
  }
  if (asking === "delete") return <AskingToDelete name={name} onDelete={() => void onKeep({ ok: true, kept: deleted(yours, name, name) })} onKeep={deleteQuestion.dismiss} />;
  return (
    <>
      <button type="button" aria-label={`Rename ${name}`} onClick={() => setAsking("rename")}>
        Rename…
      </button>
      <button ref={deleteQuestion.opener} type="button" aria-label={`Delete ${name}`} onClick={() => setAsking("delete")}>
        Delete…
      </button>
    </>
  );
}
