import { memo } from "react";

import type { KindOfChangeView, SavedChatEntry } from "../bridge";
import { howAccepted, pastStanding } from "./entries";
import { NO_ANSWERS, nothing, ProposalCard } from "./ProposalCard";
import { SettingsCard } from "./SettingsCard";

function EarlierEntry({ entry, kinds }: { entry: SavedChatEntry; kinds: readonly KindOfChangeView[] }) {
  const { proposal } = entry;
  return (
    <div data-entry className={`chat-entry from-${entry.from} is-earlier`}>
      {entry.text}
      {proposal && <ProposalCard past kinds={kinds} open={null} accepted={howAccepted(proposal)} {...NO_ANSWERS} />}
      {entry.settings?.map((change, index) => (
        <SettingsCard key={index} change={change} standing={pastStanding(change)} onUndo={nothing} />
      ))}
    </div>
  );
}

interface EarlierProps {
  earlier: SavedChatEntry[] | null;
  kinds: readonly KindOfChangeView[];
}

export const sameKinds = (a: readonly KindOfChangeView[], b: readonly KindOfChangeView[]) =>
  a.length === b.length && a.every((kind, place) => kind.kind === b[place].kind && kind.wording === b[place].wording);

const unchanged = (before: EarlierProps, after: EarlierProps) => before.earlier === after.earlier && sameKinds(before.kinds, after.kinds);

export const EarlierConversation = memo(function EarlierConversation({ earlier, kinds }: EarlierProps) {
  return earlier?.map((entry, index) => <EarlierEntry key={index} entry={entry} kinds={kinds} />);
}, unchanged);
