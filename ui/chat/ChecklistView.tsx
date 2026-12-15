import type { Checklist, ChecklistStepState } from "../model/checklist";

const STATE_WORDS: Record<ChecklistStepState, string> = {
  not_started: "Not started",
  working: "Working on now",
  done: "Done",
};

const MARKS: Record<ChecklistStepState, string> = {
  not_started: "○",
  working: "◐",
  done: "✓",
};

export function ChecklistView({ checklist }: { checklist: Checklist | null | undefined }) {
  if (!checklist) return null;
  return (
    <div role="group" aria-label="Claude's plan" className="checklist">
      <p className="checklist-title">
        <strong>{checklist.title}</strong>
      </p>
      <ol>
        {checklist.steps.map(({ step, state }, place) => (
          <li key={place} className={`checklist-step is-${state}`}>
            <span role="img" aria-label={STATE_WORDS[state]} title={STATE_WORDS[state]} className="checklist-mark">
              {MARKS[state]}
            </span>
            <span className="checklist-words">{step}</span>
          </li>
        ))}
      </ol>
    </div>
  );
}
