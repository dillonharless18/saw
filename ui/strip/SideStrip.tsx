import { hoverWords, isChosen, STRIP_ENTRIES, type StripEntry, type StripEntryId, type StripNow } from "./stripEntries";
import { STRIP_ICONS } from "./StripIcons";

interface SideStripProps {
  now: StripNow;
  spoken: Partial<Record<StripEntryId, string>>;
  onEntry(id: StripEntryId): void;
}

function StripButton({ entry, now, spoken, onEntry }: { entry: StripEntry } & SideStripProps) {
  return (
    <button
      type="button"
      data-strip-entry={entry.id}
      aria-label={spoken[entry.id] ?? entry.name}
      aria-pressed={isChosen(entry.id, now)}
      title={hoverWords(entry, spoken[entry.id])}
      onClick={() => onEntry(entry.id)}
    >
      {STRIP_ICONS[entry.id]}
      <span aria-hidden="true">{entry.label}</span>
    </button>
  );
}

export function SideStrip(props: SideStripProps) {
  const at = (place: StripEntry["at"]) => STRIP_ENTRIES.filter((entry) => entry.at === place).map((entry) => <StripButton key={entry.id} entry={entry} {...props} />);
  return (
    <nav className="side-strip" aria-label="Panels">
      {at("top")}
      <span className="side-strip-gap" />
      {at("foot")}
    </nav>
  );
}
