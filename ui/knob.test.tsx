import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { Knob } from "./Knob";
import { KNOB_TRAVEL_PX } from "./sliderSteps";

afterEach(cleanup);

function renderKnob(value = 0) {
  const onChange = vi.fn(async () => {});
  render(
    <Knob name="Bass: pan" label="Pan" arc="fromCentre" min={-100} max={100} rest={0} value={value} readout={String} title={(readout) => `pan ${readout}`} onChange={onChange} />,
  );
  return { onChange, knob: screen.getByRole("slider", { name: "Bass: pan" }) };
}

describe("a knob", () => {
  it("is a slider a screen reader names, that the keyboard reaches and turns", async () => {
    const { knob, onChange } = renderKnob(10);

    expect(knob.tabIndex).toBe(0);
    expect(knob.getAttribute("aria-orientation")).toBe("vertical");
    expect(knob.getAttribute("aria-valuetext")).toBe("10");
    await act(async () => {
      fireEvent.keyDown(knob, { key: "ArrowUp" });
    });
    await act(async () => {
      fireEvent.keyDown(knob, { key: "Home" });
    });
    expect(onChange.mock.calls).toEqual([[11], [-100]]);
  });

  it("turns as the pointer drags up or down from where it was pressed, not to where it was pressed", async () => {
    const { knob, onChange } = renderKnob(0);

    await act(async () => {
      fireEvent.mouseDown(knob, { button: 0, clientY: 300 });
    });
    expect(onChange).not.toHaveBeenCalled();
    await act(async () => {
      fireEvent.mouseMove(window, { buttons: 1, clientY: 300 - KNOB_TRAVEL_PX / 4 });
    });
    await act(async () => {
      fireEvent.mouseUp(window, { button: 0 });
    });

    expect(onChange.mock.calls).toEqual([[50]]);
  });

  it("goes back to rest on an Option-click", async () => {
    const { knob, onChange } = renderKnob(40);

    await act(async () => {
      fireEvent.mouseDown(knob, { button: 0, altKey: true, clientY: 300 });
    });

    expect(onChange.mock.calls).toEqual([[0]]);
  });
});
