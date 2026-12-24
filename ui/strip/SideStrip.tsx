import type { MenuAt } from "../useKeptOnScreen";
import { hoverWords, isChosen, type StripEntry, type StripEntryId, type StripNow } from "./stripEntries";
import { STRIP_ICONS } from "./StripIcons";

interface StripButtonProps {
  now: StripNow;
  spoken: Partial<Record<StripEntryId, string>>;
  onEntry(id: StripEntryId): void;
}

interface SideStripProps extends StripButtonProps {
  shown: readonly StripEntry[];
  onCustomizeMenu(at: MenuAt): void;
}

function StripButton({ entry, now, spoken, onEntry }: { entry: StripEntry } & StripButtonProps) {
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

export function SideStrip({ shown, onCustomizeMenu, ...buttons }: SideStripProps) {
  const at = (place: StripEntry["at"]) => shown.filter((entry) => entry.at === place).map((entry) => <StripButton key={entry.id} entry={entry} {...buttons} />);
  return (
    <nav
      className="side-strip"
      aria-label="Panels"
      onContextMenu={(event) => {
        event.preventDefault();
        onCustomizeMenu({ x: event.clientX, y: event.clientY });
      }}
    >
      {at("top")}
      <span className="side-strip-gap" />
      {at("foot")}
    </nav>
  );
}
