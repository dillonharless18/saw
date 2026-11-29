import { inEffect, undoneWords, type SettingsChange, type Standing } from "./entries";

interface SettingsCardProps {
  change: Pick<SettingsChange, "changes">;
  standing: Standing;
  onUndo(): void;
}

export function SettingsCard({ change, standing, onUndo }: SettingsCardProps) {
  const undone = undoneWords(standing);
  return (
    <div role="group" aria-label="Project changed" className={`settings-card${inEffect(standing) ? "" : " is-undone"}`}>
      <p>
        <strong>Project changed</strong>
      </p>
      <ul>
        {change.changes.map((line, index) => (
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
      {undone && <p className="muted small">{undone}</p>}
    </div>
  );
}
