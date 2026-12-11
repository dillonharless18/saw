import { inEffect, type Standing } from "./entries";
import { UndoneNote } from "./UndoneNote";

export interface SettingsStep {
  key: number;
  lines: readonly string[];
  standing: Standing;
  onUndo(): void;
}

export function SettingsCard({ steps }: { steps: readonly SettingsStep[] }) {
  if (steps.length === 0) return null;
  return (
    <div role="group" aria-label="Project changed" className="settings-card">
      <p>
        <strong>Project changed</strong>
      </p>
      {steps.map(({ key, ...step }) => (
        <ChangeLines key={key} {...step} />
      ))}
    </div>
  );
}

function ChangeLines({ lines, standing, onUndo }: Omit<SettingsStep, "key">) {
  return (
    <>
      <ul className={inEffect(standing) ? undefined : "is-undone"}>
        {lines.map((line, index) => (
          <li key={index}>{line}</li>
        ))}
      </ul>
      {standing === "latest" && (
        <div className="proposal-actions">
          <button type="button" onClick={onUndo}>
            Undo
          </button>
        </div>
      )}
      <UndoneNote standing={standing} />
    </>
  );
}
