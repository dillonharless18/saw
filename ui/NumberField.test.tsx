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
