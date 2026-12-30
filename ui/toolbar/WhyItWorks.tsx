import type { NoteView, ProjectView } from "../bridge";
import { selectedBars, WHY_IT_WORKS, type WhyBars } from "../model/whyItWorks/whyFacts";

interface WhyItWorksProps {
  readonly notes: readonly NoteView[];
  readonly meter: Pick<ProjectView, "ticksPerBar">;
  readonly answering: boolean;
  readonly onAsk: (bars: WhyBars) => void;
}

const ASK = "Ask Claude what SAW finds in the selection's bars. Nothing changes";
const WAIT = "Claude is answering; ask when it has finished";

export function WhyItWorks({ notes, meter, answering, onAsk }: WhyItWorksProps) {
  const bars = selectedBars(notes, meter);
  if (!bars) return null;
  return (
    <button type="button" className="tool" title={answering ? WAIT : ASK} aria-disabled={answering} onClick={() => !answering && onAsk(bars)}>
      {WHY_IT_WORKS}
    </button>
  );
}
