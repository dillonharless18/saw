import { describe, expect, it } from "vitest";

import {
  answersForModel,
  answersSaved,
  askedCard,
  currentQuestion,
  isFinished,
  questionsAsked,
  withAnswer,
  withMessageInstead,
  withStop,
  type Question,
} from "./questions";

const tempo = {
  question: "How fast should the chorus be?",
  choices: [
    { label: "Keep 100 BPM", line: "The verse and chorus stay together." },
    { label: "Push to 112 BPM", line: "More drive, a clear lift." },
  ],
  recommended: 1,
};

const drums = {
  question: "Which drums?",
  choices: [
    { label: "Four on the floor", line: "A kick on every beat." },
    { label: "Breakbeat", line: "Syncopated, busier." },
    { label: "None", line: "Leave the chorus without drums." },
  ],
  recommended: -1,
};

function asked(input: unknown): Question[] {
  const checked = questionsAsked(input);
  if ("refusal" in checked) throw new Error(checked.refusal);
  return checked.request;
}

const refusalOf = (input: unknown) => {
  const checked = questionsAsked(input);
  return "refusal" in checked ? checked.refusal : null;
};

describe("the questions Claude asks", () => {
  it("puts the recommended choice first and marks it", () => {
    const [question] = asked({ questions: [tempo] });

    expect(question.question).toBe("How fast should the chorus be?");
    expect(question.choices).toEqual([
      { label: "Push to 112 BPM", line: "More drive, a clear lift.", recommended: true },
      { label: "Keep 100 BPM", line: "The verse and chorus stay together.", recommended: false },
    ]);
  });

  it("marks none when recommended is -1, and keeps the order", () => {
    const [, question] = asked({ questions: [tempo, drums] });

    expect(question.choices.map((choice) => [choice.label, choice.recommended])).toEqual([
      ["Four on the floor", false],
      ["Breakbeat", false],
      ["None", false],
    ]);
  });

  it("refuses fewer than 2 or more than 4 choices", () => {
    expect(refusalOf({ questions: [{ ...tempo, choices: tempo.choices.slice(0, 1), recommended: 0 }] })).toMatch(/2 to 4 choices/);
    const five = Array.from({ length: 5 }, (_, n) => ({ label: `${n}`, line: "" }));
    expect(refusalOf({ questions: [{ ...tempo, choices: five }] })).toMatch(/2 to 4 choices/);
  });

  it("refuses no questions or more than 4", () => {
    expect(refusalOf({ questions: [] })).toMatch(/1 to 4 questions/);
    expect(refusalOf({ questions: [tempo, tempo, tempo, tempo, tempo] })).toMatch(/1 to 4 questions/);
  });

  it("refuses a recommended place that is not one of the choices", () => {
    expect(refusalOf({ questions: [{ ...tempo, recommended: 2 }] })).toMatch(/recommended/);
  });

  it("refuses an empty question or a choice without a label", () => {
    expect(refusalOf({ questions: [{ ...tempo, question: " " }] })).toMatch(/question/);
    expect(refusalOf({ questions: [{ ...tempo, choices: [{ label: "", line: "x" }, tempo.choices[1]] }] })).toMatch(/label/);
  });

  it("refuses two choices with the same label", () => {
    expect(refusalOf({ questions: [{ ...tempo, choices: [tempo.choices[0], { ...tempo.choices[1], label: "Keep 100 BPM" }] }] })).toMatch(/label of its own/);
  });

  it("takes a line left empty", () => {
    const [question] = asked({ questions: [{ ...tempo, choices: [{ label: "A", line: "" }, { label: "B", line: "" }], recommended: -1 }] });

    expect(question.choices[0]).toEqual({ label: "A", line: "", recommended: false });
  });
});

describe("a question card", () => {
  const card = () => askedCard(asked({ questions: [tempo, drums] }));

  it("asks each question in turn, and is finished once the last is answered", () => {
    const first = card();
    expect(currentQuestion(first)?.question).toBe("How fast should the chorus be?");

    const second = withAnswer(first, { how: "chose", said: "Push to 112 BPM" });
    expect(currentQuestion(second)?.question).toBe("Which drums?");
    expect(isFinished(second)).toBe(false);

    const done = withAnswer(second, { how: "typed", said: "Just a shaker" });
    expect(currentQuestion(done)).toBeNull();
    expect(isFinished(done)).toBe(true);
    expect(withAnswer(done, { how: "chose", said: "None" })).toBe(done);
  });

  it("gives Claude each question with the user's answer", () => {
    const done = withAnswer(withAnswer(card(), { how: "chose", said: "Push to 112 BPM" }), { how: "typed", said: "Just a shaker" });

    expect(answersForModel(done)).toBe(
      'How fast should the chorus be? The user chose "Push to 112 BPM".\n' + 'Which drums? The user typed their own answer: "Just a shaker".',
    );
  });

  it("is answered by a message written instead, which ends it", () => {
    const instead = withMessageInstead(card(), "actually, make it half time");

    expect(isFinished(instead)).toBe(true);
    expect(answersForModel(instead)).toBe(
      'How fast should the chorus be? The user did not choose and wrote this instead: "actually, make it half time".\n' +
        "Which drums? Not answered.",
    );
  });

  it("ends unanswered when the user stops the reply", () => {
    const stopped = withStop(withAnswer(card(), { how: "chose", said: "Keep 100 BPM" }));

    expect(isFinished(stopped)).toBe(true);
    expect(answersForModel(stopped)).toBe(
      'How fast should the chorus be? The user chose "Keep 100 BPM".\nWhich drums? Not answered: the user stopped the reply.',
    );
  });

  it("keeps each question and its answer as lines for the saved conversation", () => {
    const instead = withMessageInstead(withAnswer(card(), { how: "chose", said: "Keep 100 BPM" }), "no drums at all");

    expect(answersSaved(instead)).toEqual([
      'Asked you "How fast should the chorus be?": you chose Keep 100 BPM',
      'Asked you "Which drums?": you wrote instead: no drums at all',
    ]);
  });
});
