import type { TrackExported } from "../bridge";

export interface ExportedCardsProps {
  exported: readonly TrackExported[] | undefined;
  onShowInFinder(path: string): void;
}

export function ExportedCards({ exported, onShowInFinder }: ExportedCardsProps) {
  return exported?.map((file, place) => (
    <div key={`${file.inFinder}-${place}`} role="group" aria-label={`Exported ${file.fileName}`} className="question-card">
      <p className="muted small">Exported</p>
      <p>“{file.fileName}”</p>
      <div className="proposal-actions">
        <button type="button" onClick={() => onShowInFinder(file.inFinder)}>
          Show in Finder
        </button>
      </div>
    </div>
  ));
}
