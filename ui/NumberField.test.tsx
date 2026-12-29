import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";

import { NumberField, stepFrom, stillAhead } from "./NumberField";

afterEach(cleanup);

describe("a number field's steps sent ahead of the core", () => {
  it("steps from the core's value when nothing is waiting for an answer", () => {
    expect(stepFrom(50, [])).toBe(50);
  });

  it("steps from the last value sent while the core has not answered", () => {
    expect(stepFrom(50, [60, 70])).toBe(70);
  });

  it("keeps the values sent after the one the core now shows", () => {
    expect(stillAhead([60, 70, 60], 60)).toEqual([70, 60]);
  });

  it("drops every value up to the one the core shows when it answers two of them at once", () => {
    expect(stillAhead([60, 70, 60], 70)).toEqual([60]);
  });

  it("drops them all when the core shows a value it was not sent, such as an undo's", () => {
    expect(stillAhead([60, 70], 50)).toEqual([]);
  });

  it("drops them all when the core shows no value", () => {
    expect(stillAhead([60], null)).toEqual([]);
  });
});

describe("a number field stepped with the arrow keys", () => {
  const props = { label: "Glide", min: 0, max: 1000, pattern: /^\d+$/, range: "0 to 1000", size: 4, step: 10 };

  function renderField() {
    const onChange = vi.fn<(value: number) => void>();
    const field = (revision: number) => <NumberField {...props} value={50} revision={revision} onChange={onChange} />;
    const { rerender } = render(field(0));
    return { onChange, answerElsewhere: () => rerender(field(1)), user: userEvent.setup() };
  }

  const box = () => screen.getByRole("textbox", { name: "Glide" });

  it("keeps stepping from the last value sent when the core answers an edit that leaves this value alone", async () => {
    const { onChange, answerElsewhere, user } = renderField();

    await user.click(box());
    await user.keyboard("{ArrowUp}");
    answerElsewhere();
    await user.keyboard("{ArrowUp}");

    expect(onChange.mock.calls).toEqual([[60], [70]]);
  });

  it("steps from the core's value again once the field is left and come back to", async () => {
    const { onChange, user } = renderField();

    await user.click(box());
    await user.keyboard("{ArrowUp}");
    await user.tab();
    await user.click(box());
    await user.keyboard("{ArrowUp}");

    expect(onChange.mock.calls).toEqual([[60], [60]]);
  });
});

describe("a number field whose steps make a run", () => {
  const props = { label: "Tempo", min: 20, max: 300, pattern: /^\d+(\.\d{1,2})?$/, range: "20 to 300", size: 6, step: 1 };

  function renderField(value = 120) {
    const onChange = vi.fn<(value: number) => void>();
    const onStep = vi.fn<(value: number) => void>();
    const onStepsEnd = vi.fn<() => void>();
    render(<NumberField {...props} value={value} revision={0} onChange={onChange} onStep={onStep} onStepsEnd={onStepsEnd} />);
    return { onChange, onStep, onStepsEnd, user: userEvent.setup() };
  }

  const box = () => screen.getByRole("textbox", { name: "Tempo" });

  it("sends each press as a step of the run, not as a change", async () => {
    const { onChange, onStep, user } = renderField();

    await user.click(box());
    await user.keyboard("{ArrowUp}{ArrowUp}{ArrowDown}");

    expect(onStep.mock.calls).toEqual([[121], [122], [121]]);
    expect(onChange).not.toHaveBeenCalled();
  });

  it("repeats while a key is held", async () => {
    const { onStep, user } = renderField();

    await user.click(box());
    await user.keyboard("{ArrowUp>3/}");

    expect(onStep.mock.calls).toEqual([[121], [122], [123]]);
  });

  it("moves a tempo that is not a whole number by 1 and keeps its fraction", async () => {
    const { onStep, user } = renderField(31.01);

    await user.click(box());
    await user.keyboard("{ArrowUp}{ArrowDown}{ArrowDown}");

    expect(onStep.mock.calls).toEqual([[32.01], [31.01], [30.01]]);
  });

  it("stops at its limits", async () => {
    const { onStep, user } = renderField(299.5);

    await user.click(box());
    await user.keyboard("{ArrowUp}{ArrowUp}");

    expect(onStep.mock.calls).toEqual([[300]]);
  });

  it.each([
    ["clicking elsewhere", "{/}"],
    ["Enter", "{Enter}"],
    ["Escape", "{Escape}"],
    ["Tab", "{Tab}"],
  ])("ends the run on %s", async (_way, keys) => {
    const { onStepsEnd, user } = renderField();

    await user.click(box());
    await user.keyboard("{ArrowUp}{ArrowUp}");
    expect(onStepsEnd).not.toHaveBeenCalled();
    if (keys === "{/}") await user.click(document.body);
    else await user.keyboard(keys);

    expect(onStepsEnd).toHaveBeenCalledTimes(1);
  });

  it("ends the run when a number is typed, and Enter then sends what was typed as a change", async () => {
    const { onChange, onStepsEnd, user } = renderField();

    await user.click(box());
    await user.keyboard("{ArrowUp}");
    await user.clear(box());
    expect(onStepsEnd).toHaveBeenCalledTimes(1);
    await user.keyboard("90{Enter}");

    expect(onChange.mock.calls).toEqual([[90]]);
  });

  it("ends no run that never began", async () => {
    const { onStepsEnd, user } = renderField();

    await user.click(box());
    await user.keyboard("{Enter}");

    expect(onStepsEnd).not.toHaveBeenCalled();
  });
});
