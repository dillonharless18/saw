import type { Checked } from "./toolRequests";

export const STEP_STATES = ["not_started", "working", "done"] as const;

export type ChecklistStepState = (typeof STEP_STATES)[number];

export interface ChecklistStep {
  step: string;
  state: ChecklistStepState;
}

export interface Checklist {
  title: string;
  steps: readonly ChecklistStep[];
}

export const MOST_CHECKLIST_STEPS = 10;

const refused = (refusal: string) => ({ refusal });

const fieldsOf = (input: unknown) => (input ?? {}) as Record<string, unknown>;

const isWords = (value: unknown): value is string => typeof value === "string" && value.trim() !== "";

const isChecklistStepState = (value: unknown): value is ChecklistStepState => STEP_STATES.some((state) => state === value);

function stepAsked(value: unknown): Checked<ChecklistStep> {
  const { step, state } = fieldsOf(value);
  if (!isWords(step)) return refused("each step needs its words.");
  if (!isChecklistStepState(state)) return refused(`a step's state is ${STEP_STATES.slice(0, -1).join(", ")} or ${STEP_STATES.at(-1)}.`);
  return { request: { step: step.trim(), state } };
}

const isAStep = (checked: Checked<ChecklistStep>): checked is { request: ChecklistStep } => "request" in checked;

const isARefusal = (checked: Checked<ChecklistStep>): checked is { refusal: string } => "refusal" in checked;

const workingAtOnce = (steps: readonly ChecklistStep[]) => steps.filter((step) => step.state === "working").length;

export function checklistAsked(input: unknown): Checked<Checklist> {
  const { title, steps } = fieldsOf(input);
  if (!isWords(title)) return refused("the checklist needs a title.");
  if (!Array.isArray(steps) || steps.length < 1 || steps.length > MOST_CHECKLIST_STEPS) {
    return refused(`the checklist has 1 to ${MOST_CHECKLIST_STEPS} steps.`);
  }
  const checked = steps.map(stepAsked);
  const refusal = checked.find(isARefusal);
  if (refusal) return refusal;
  const asked = checked.filter(isAStep).map((one) => one.request);
  if (workingAtOnce(asked) > 1) return refused("keep one step working at a time.");
  return { request: { title: title.trim(), steps: asked } };
}

const doneCount = ({ steps }: Checklist) => steps.filter((step) => step.state === "done").length;

export const checklistTold = (checklist: Checklist): string =>
  `Shown in the chat, ${doneCount(checklist)} of ${checklist.steps.length} steps done. Call update_checklist again ` +
  "as each step starts and ends; don't repeat the checklist in your reply.";

const stoppedWorking = (step: ChecklistStep): ChecklistStep => (step.state === "working" ? { ...step, state: "not_started" } : step);

export const asLeftWhenTheReplyEnded = (checklist: Checklist): Checklist => ({ ...checklist, steps: checklist.steps.map(stoppedWorking) });
