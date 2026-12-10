import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { afterEach, describe, expect, it } from "vitest";

import { Slider, SLIDER_END_INSET } from "./Slider";

afterEach(cleanup);

const MIN = -100;
const MAX = 100;
const REST = 0;
const WIDTH = 200 + 2 * SLIDER_END_INSET;

type Heard = { started: true } | { value: number } | { ended: true };

function ProjectHeldPan({ from, heard }: { from: number; heard: Heard[] }) {
  const [held, setHeld] = useState(from);
  return (
    <Slider
      name="Pan"
      min={MIN}
      max={MAX}
      rest={REST}
      value={held}
      readout={(at) => (at === 0 ? "C" : at < 0 ? `L${-at}` : `R${at}`)}
      title={(readout) => `Pan: ${readout}`}
      onChange={async (at) => {
        heard.push({ value: at });
        setHeld(at);
      }}
      onDragStart={() => heard.push({ started: true })}
      onDragEnd={() => heard.push({ ended: true })}
    />
  );
}

function renderPan(from = REST) {
  const heard: Heard[] = [];
  const view = render(<ProjectHeldPan from={from} heard={heard} />);
  return { heard, view };
}

const slider = () => {
  const element = screen.getByRole("slider", { name: "Pan" });
  element.getBoundingClientRect = () => ({ left: 0, width: WIDTH, top: 0, height: 16 }) as DOMRect;
  return element;
};
const at = (value: number) => ({ clientX: SLIDER_END_INSET + (value - MIN) });
const position = () => Number(slider().getAttribute("aria-valuenow"));

const press = (value: number, init: object = {}) =>
  act(async () => {
    fireEvent.mouseDown(slider(), { button: 0, ...at(value), ...init });
  });
const dragTo = (value: number) =>
  act(async () => {
    fireEvent.mouseMove(window, { buttons: 1, ...at(value) });
  });
const letGo = () =>
  act(async () => {
    fireEvent.mouseUp(window, { button: 0 });
  });
const key = (name: string, init: object = {}) =>
  act(async () => {
    fireEvent.keyDown(slider(), { key: name, ...init });
  });

describe("a slider from -100 to 100 resting at 0", () => {
  it("reports the start of a drag, the values during it, and its end", async () => {
    const { heard } = renderPan();

    await press(-40);
    await dragTo(-10);
    await dragTo(25);
    await letGo();
    await dragTo(80);

    expect(heard).toEqual([{ started: true }, { value: -40 }, { value: -10 }, { value: 25 }, { ended: true }]);
  });

  it("says where it stands through its range, its readout and a tooltip built from it", async () => {
    renderPan(-30);

    expect(slider().getAttribute("aria-valuemin")).toBe(String(MIN));
    expect(slider().getAttribute("aria-valuemax")).toBe(String(MAX));
    expect(position()).toBe(-30);
    expect(slider().getAttribute("aria-valuetext")).toBe("L30");
    expect(slider().getAttribute("title")).toBe("Pan: L30");
    expect(slider().querySelector<HTMLElement>(".slider-fill")?.style.width).toBe("35%");
    expect(slider().querySelector<HTMLElement>(".slider-thumb")?.style.left).toBe("35%");
  });

  it("goes to its rest point on an Option-click, which is no drag", async () => {
    const { heard } = renderPan(60);

    await press(-70, { altKey: true });
    await dragTo(-50);
    await letGo();

    expect(heard).toEqual([{ value: REST }]);
    expect(position()).toBe(REST);
  });

  it("moves by 1 with the arrow keys, or by 10 with Shift, and no key press is a drag", async () => {
    const { heard } = renderPan(-50);

    await key("ArrowRight");
    await key("ArrowUp", { shiftKey: true });
    await key("ArrowLeft");
    await key("ArrowDown", { shiftKey: true });
    await key("ArrowDown", { shiftKey: true });

    expect(heard).toEqual([{ value: -49 }, { value: -39 }, { value: -40 }, { value: -50 }, { value: -60 }]);
    expect(position()).toBe(-60);
  });

  it("stops at its ends, below its middle as above it", async () => {
    const { heard } = renderPan(-95);

    await key("ArrowLeft", { shiftKey: true });
    await press(0);
    await dragTo(160);
    await letGo();

    expect(heard).toEqual([{ value: MIN }, { started: true }, { value: REST }, { value: MAX }, { ended: true }]);
  });

  it("still reports the end of a drag cut short by the slider going away", async () => {
    const { heard, view } = renderPan();

    await press(20);
    view.unmount();

    expect(heard).toEqual([{ started: true }, { value: 20 }, { ended: true }]);
    fireEvent.mouseUp(window, { button: 0 });
    fireEvent.mouseMove(window, { buttons: 1, ...at(60) });
    expect(heard).toHaveLength(3);
  });

  it("ends a drag whose end it never saw before a new one starts", async () => {
    const { heard } = renderPan();

    await press(20);
    await press(-20);
    await letGo();

    expect(heard).toEqual([
      { started: true },
      { value: 20 },
      { ended: true },
      { started: true },
      { value: -20 },
      { ended: true },
    ]);
  });

  it("ends a drag when the button is seen to be up, and when the window loses the pointer", async () => {
    const { heard } = renderPan();

    await press(20);
    await act(async () => {
      fireEvent.mouseMove(window, { buttons: 0, ...at(50) });
    });
    await press(-20);
    await act(async () => {
      fireEvent.blur(window);
    });

    expect(heard).toEqual([
      { started: true },
      { value: 20 },
      { ended: true },
      { started: true },
      { value: -20 },
      { ended: true },
    ]);
  });
});

describe("a slider whose value comes to be set elsewhere mid-drag", () => {
  function CurveTakesOver({ heard, setBy }: { heard: Heard[]; setBy?: (readout: string) => string }) {
    return (
      <Slider
        name="Pan"
        min={MIN}
        max={MAX}
        rest={REST}
        value={REST}
        readout={String}
        title={(readout) => `Pan: ${readout}`}
        setBy={setBy}
        onChange={async (value) => {
          heard.push({ value });
        }}
        onDragStart={() => heard.push({ started: true })}
        onDragEnd={() => heard.push({ ended: true })}
      />
    );
  }

  it("ends the drag and follows no further moves", async () => {
    const heard: Heard[] = [];
    const view = render(<CurveTakesOver heard={heard} />);
    await press(10);

    await act(async () => {
      view.rerender(<CurveTakesOver heard={heard} setBy={(readout) => `Set by its curve: ${readout}`} />);
    });
    await dragTo(50);

    expect(heard).toEqual([{ started: true }, { value: 10 }, { ended: true }]);
    expect(slider().getAttribute("title")).toBe("Set by its curve: 0");
  });
});
