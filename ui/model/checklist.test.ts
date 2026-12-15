import { describe, expect, it } from "vitest";

import { asLeftWhenTheReplyEnded, checklistAsked, checklistTold, MOST_CHECKLIST_STEPS, type Checklist } from "./checklist";

const verse = (input: object = {}) => ({
  title: "Building the verse",
  steps: [
    { step: "Drums", state: "done" },
    { step: "Bass", state: "working" },
    { step: "Chords", state: "not_started" },
  ],
  ...input,
});

const refusalOf = (input: unknown) => {
  const checked = checklistAsked(input);
  return "refusal" in checked ? checked.refusal : null;
};

describe("a checklist Claude asks to show", () => {
  it("is its title and its steps, each in its state, trimmed", () => {
    expect(checklistAsked(verse({ title: "  Building the verse " }))).toEqual({
      request: {
        title: "Building the verse",
        steps: [
          { step: "Drums", state: "done" },
          { step: "Bass", state: "working" },
          { step: "Chords", state: "not_started" },
        ],
      },
    });
  });

  it("is refused without a title, without steps, with too many steps, or with a step without words", () => {
    expect(refusalOf(verse({ title: " " }))).toMatch(/title/);
    expect(refusalOf(verse({ steps: [] }))).toMatch(/1 to 10 steps/);
    expect(refusalOf(verse({ steps: Array.from({ length: MOST_CHECKLIST_STEPS + 1 }, () => ({ step: "More", state: "not_started" })) }))).toMatch(/1 to 10 steps/);
    expect(refusalOf(verse({ steps: [{ step: "", state: "done" }] }))).toMatch(/words/);
    expect(refusalOf(null)).toMatch(/title/);
  });

  it("is refused with a state it doesn't know, or with two steps working at once", () => {
    expect(refusalOf(verse({ steps: [{ step: "Drums", state: "started" }] }))).toMatch(/not_started, working or done/);
    expect(
      refusalOf(verse({ steps: [{ step: "Drums", state: "working" }, { step: "Bass", state: "working" }] })),
    ).toMatch(/one step working/);
  });
});

describe("what Claude is told once the checklist shows", () => {
  it("counts the steps done", () => {
    const checked = checklistAsked(verse());
    if (!("request" in checked)) throw new Error(checked.refusal);
    expect(checklistTold(checked.request)).toMatch(/^Shown in the chat, 1 of 3 steps done\./);
  });
});

describe("a checklist when the reply ends", () => {
  it("shows a step still working as not started, and keeps the others as they were", () => {
    const working: Checklist = { title: "Verse", steps: [{ step: "Drums", state: "done" }, { step: "Bass", state: "working" }, { step: "Chords", state: "not_started" }] };

    expect(asLeftWhenTheReplyEnded(working).steps.map((step) => step.state)).toEqual(["done", "not_started", "not_started"]);
  });
});
