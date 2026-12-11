import { inEffect, type SettingsChange, type Standing } from "./entries";
import { UndoneNote } from "./UndoneNote";

interface SettingsCardProps {
  change: Pick<SettingsChange, "changes">;
  standing: Standing;
  onUndo(): void;
}

export function SettingsCard({ change, standing, onUndo }: SettingsCardProps) {
  return (
    <div role="group" aria-label="Project changed" className={`settings-card${inEffect(standing) ? "" : " is-undone"}`}>
      <p>
        <strong>Project changed</strong>
      </p>
      <ChangeLines lines={change.changes} standing={standing} onUndo={onUndo} />
    </div>
  );
}

function ChangeLines({ lines, standing, onUndo }: { lines: readonly string[]; standing: Standing; onUndo(): void }) {
  return (
    <>
      <ul>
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
