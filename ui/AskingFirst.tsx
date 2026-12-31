import { useId } from "react";

import { dismissingOnClick, dismissingOnEscape, type Dismiss } from "./givingKeysBack";

export type QuestionShape = { above: true } | { above: false; className: string };

export interface AskingFirstProps {
  label: string;
  question: string;
  shape: QuestionShape;
  className: string;
  act: string;
  onAct(event: React.MouseEvent): void;
  keep: string;
  onKeep: Dismiss;
  onEscape?: Dismiss;
}

function Question({ id, question, shape }: { id: string; question: string; shape: QuestionShape }) {
  if (shape.above) return <p id={id}>{question}</p>;
  return (
    <span id={id} className={shape.className}>
      {question}
    </span>
  );
}

export function AskingFirst({ label, question, shape, className, act, onAct, keep, onKeep, onEscape = onKeep }: AskingFirstProps) {
  const asked = useId();
  return (
    <div role="group" aria-label={label} aria-describedby={asked} className={className} onKeyDown={dismissingOnEscape(onEscape)}>
      <Question id={asked} question={question} shape={shape} />
      <button type="button" onClick={onAct}>
        {act}
      </button>
      <button type="button" autoFocus aria-describedby={asked} onClick={dismissingOnClick(onKeep)}>
        {keep}
      </button>
    </div>
  );
}
