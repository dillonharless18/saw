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

export type AnswerHow = "chose" | "typed" | "wroteInstead" | "notAnswered";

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

const choiceOf = ({ label, line }: Record<string, unknown>): Omit<Choice, "recommended"> | null =>
  isWords(label) && typeof line === "string" ? { label: label.trim(), line: line.trim() } : null;

function recommendedFirst(choices: readonly Omit<Choice, "recommended">[], recommended: number): Choice[] {
  const marked = choices.map((choice, place) => ({ ...choice, recommended: place === recommended }));
  return [...marked.filter((choice) => choice.recommended), ...marked.filter((choice) => !choice.recommended)];
}

function questionAsked(value: unknown): Checked<Question> {
  const { question, choices, recommended } = fieldsOf(value);
  if (!isWords(question)) return refused("each question needs its question as text.");
  if (!Array.isArray(choices) || !isWithin(choices.length, FEWEST_CHOICES, MOST_CHOICES))
    return refused(`each question needs ${FEWEST_CHOICES} to ${MOST_CHOICES} choices.`);
  const checked = choices.map((choice) => choiceOf(fieldsOf(choice)));
  if (checked.some((choice) => choice === null)) return refused("each choice needs a label (text) and a line (text, which may be empty).");
  const isPlace = typeof recommended === "number" && Number.isInteger(recommended) && recommended >= NO_RECOMMENDATION && recommended < choices.length;
  if (!isPlace) return refused("recommended must be the place of the recommended choice, counted from 0, or -1 for none.");
  return { request: { question: question.trim(), choices: recommendedFirst(checked as Omit<Choice, "recommended">[], recommended) } };
}

export function questionsAsked(input: unknown): Checked<Question[]> {
  const { questions } = fieldsOf(input);
  if (!Array.isArray(questions) || !isWithin(questions.length, 1, MOST_QUESTIONS)) return refused(`ask 1 to ${MOST_QUESTIONS} questions.`);
  const asked: Question[] = [];
  for (const question of questions.map(questionAsked)) {
    if ("refusal" in question) return question;
    asked.push(question.request);
  }
  return { request: asked };
}

export const askedCard = (questions: readonly Question[]): QuestionCard => ({ questions, answers: [] });

export const isFinished = (card: QuestionCard) => card.answers.length >= card.questions.length;

export const currentQuestion = (card: QuestionCard): Question | null => card.questions[card.answers.length] ?? null;

export const withAnswer = (card: QuestionCard, answer: Answer): QuestionCard =>
  isFinished(card) ? card : { ...card, answers: [...card.answers, answer] };

const NOT_ANSWERED: Answer = { how: "notAnswered", said: "" };

const withTheRestUnanswered = (card: QuestionCard): QuestionCard => ({
  ...card,
  answers: card.questions.map((_, place) => card.answers[place] ?? NOT_ANSWERED),
});

export const withMessageInstead = (card: QuestionCard, text: string): QuestionCard =>
  withTheRestUnanswered(withAnswer(card, { how: "wroteInstead", said: text }));

export const withStop = withTheRestUnanswered;

const ANSWER_WORDS: Record<AnswerHow, (said: string) => string> = {
  chose: (said) => `The user chose "${said}".`,
  typed: (said) => `The user typed their own answer: "${said}".`,
  wroteInstead: (said) => `The user did not choose and wrote this instead: "${said}".`,
  notAnswered: () => "Not answered.",
};

const answerWords = ({ how, said }: Answer) => ANSWER_WORDS[how](said);

export const answersForModel = (card: QuestionCard): string =>
  card.questions.map((question, place) => `${question.question} ${answerWords(card.answers[place] ?? NOT_ANSWERED)}`).join("\n");
