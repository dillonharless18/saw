import type { Checked } from "./toolRequests";

export interface Choice {
  label: string;
  line: string;
  recommended: boolean;
}

export interface Question {
  question: string;
  choices: Choice[];
}

export type AnswerHow = "chose" | "typed" | "wroteInstead" | "notAnswered" | "stopped";

export interface Answer {
  how: AnswerHow;
  said: string;
}

export interface QuestionCard {
  questions: readonly Question[];
  answers: readonly Answer[];
}

export const MOST_QUESTIONS = 4;
export const FEWEST_CHOICES = 2;
export const MOST_CHOICES = 4;
export const NO_RECOMMENDATION = -1;

const refused = (refusal: string) => ({ refusal });

const fieldsOf = (input: unknown) => (input ?? {}) as Record<string, unknown>;

const isWords = (value: unknown): value is string => typeof value === "string" && value.trim() !== "";

const isWithin = (count: number, least: number, most: number) => count >= least && count <= most;

type Unmarked = Omit<Choice, "recommended">;

const choiceOf = (value: unknown): Unmarked | null => {
  const { label, line } = fieldsOf(value);
  return isWords(label) && typeof line === "string" ? { label: label.trim(), line: line.trim() } : null;
};

const isChoice = (choice: Unmarked | null): choice is Unmarked => choice !== null;

const labelsDiffer = (choices: readonly Unmarked[]) => new Set(choices.map((choice) => choice.label)).size === choices.length;

const isPlaceIn = (choices: readonly unknown[], recommended: unknown): recommended is number =>
  typeof recommended === "number" && Number.isInteger(recommended) && recommended >= NO_RECOMMENDATION && recommended < choices.length;

function recommendedFirst(choices: readonly Unmarked[], recommended: number): Choice[] {
  const marked = choices.map((choice, place) => ({ ...choice, recommended: place === recommended }));
  return [...marked.filter((choice) => choice.recommended), ...marked.filter((choice) => !choice.recommended)];
}

function questionAsked(value: unknown): Checked<Question> {
  const { question, choices, recommended } = fieldsOf(value);
  if (!isWords(question)) return refused("each question needs its question as text.");
  if (!Array.isArray(choices) || !isWithin(choices.length, FEWEST_CHOICES, MOST_CHOICES))
    return refused(`each question needs ${FEWEST_CHOICES} to ${MOST_CHOICES} choices.`);
  const checked = choices.map(choiceOf).filter(isChoice);
  if (checked.length < choices.length) return refused("each choice needs a label (text) and a line (text, which may be empty).");
  if (!labelsDiffer(checked)) return refused("each choice of a question needs a label of its own.");
  if (!isPlaceIn(choices, recommended)) return refused("recommended must be the place of the recommended choice, counted from 0, or -1 for none.");
  return { request: { question: question.trim(), choices: recommendedFirst(checked, recommended) } };
}

const isRefused = <Request,>(checked: Checked<Request>): checked is { refusal: string } => "refusal" in checked;

const isAsked = <Request,>(checked: Checked<Request>): checked is { request: Request } => "request" in checked;

export function questionsAsked(input: unknown): Checked<Question[]> {
  const { questions } = fieldsOf(input);
  if (!Array.isArray(questions) || !isWithin(questions.length, 1, MOST_QUESTIONS)) return refused(`ask 1 to ${MOST_QUESTIONS} questions.`);
  const asked = questions.map(questionAsked);
  return asked.find(isRefused) ?? { request: asked.filter(isAsked).map((question) => question.request) };
}

export const askedCard = (questions: readonly Question[]): QuestionCard => ({ questions, answers: [] });

export const isFinished = (card: QuestionCard) => card.answers.length >= card.questions.length;

export const currentQuestion = (card: QuestionCard): Question | null => card.questions[card.answers.length] ?? null;

export const withAnswer = (card: QuestionCard, answer: Answer): QuestionCard =>
  isFinished(card) ? card : { ...card, answers: [...card.answers, answer] };

const NOT_ANSWERED: Answer = { how: "notAnswered", said: "" };

const STOPPED: Answer = { how: "stopped", said: "" };

const withTheRestAs = (card: QuestionCard, rest: Answer): QuestionCard => ({
  ...card,
  answers: card.questions.map((_, place) => card.answers[place] ?? rest),
});

export const withMessageInstead = (card: QuestionCard, text: string): QuestionCard =>
  withTheRestAs(withAnswer(card, { how: "wroteInstead", said: text }), NOT_ANSWERED);

export const withNoAnswer = (card: QuestionCard): QuestionCard => withTheRestAs(card, NOT_ANSWERED);

export const withStop = (card: QuestionCard): QuestionCard => withTheRestAs(card, STOPPED);

export const isUnanswered = ({ how }: Answer) => how === "notAnswered" || how === "stopped";

const ANSWER_WORDS: Record<AnswerHow, (said: string) => string> = {
  chose: (said) => `The user chose "${said}".`,
  typed: (said) => `The user typed their own answer: "${said}".`,
  wroteInstead: (said) => `The user did not choose and wrote this instead: "${said}".`,
  notAnswered: () => "Not answered.",
  stopped: () => "Not answered: the user stopped the reply.",
};

const answerWords = ({ how, said }: Answer) => ANSWER_WORDS[how](said);

export const wasChosen = (answers: string, label: string): boolean => answers.endsWith(` ${ANSWER_WORDS.chose(label)}`);

export const answersForModel = (card: QuestionCard): string =>
  card.questions.map((question, place) => `${question.question} ${answerWords(card.answers[place] ?? NOT_ANSWERED)}`).join("\n");

const SAVED_WORDS: Record<AnswerHow, (said: string) => string> = {
  chose: (said) => `you chose ${said}`,
  typed: (said) => `you answered ${said}`,
  wroteInstead: (said) => `you wrote instead: ${said}`,
  notAnswered: () => "not answered",
  stopped: () => "not answered",
};

export const answersSaved = (card: QuestionCard): string[] =>
  card.questions.map((question, place) => {
    const { how, said } = card.answers[place] ?? NOT_ANSWERED;
    return `Asked you "${question.question}": ${SAVED_WORDS[how](said)}`;
  });
